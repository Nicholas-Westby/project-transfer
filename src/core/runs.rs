//! Running a project's commands here and collecting their output for the UI.
//! Output goes only to the UI, never to the log.

use super::state::{OutputLine, RunStatus, StateHandle};
use super::{Core, lock};
use crate::commands::{CommandOutput, Running};
use crate::model::{CommandId, InstanceId};
use crate::run_files::RunFolder;
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

/// The commands running here: one run of each at a time, whoever asked.
#[derive(Clone, Default)]
pub(super) struct Runs {
    live: Arc<Mutex<HashMap<CommandId, Live>>>,
    /// Runs here whose files are still being copied in, each with what
    /// stops it: none of them has started yet.
    copying: Arc<Mutex<HashMap<CommandId, Arc<CancellationToken>>>>,
    /// Held from finding a command free to listing its run, so that two
    /// requests for it never both start it.
    pub(super) starting: Arc<tokio::sync::Mutex<()>>,
    /// Notified when a run ends, for the runs waiting their turn.
    pub(super) ended: Arc<Notify>,
}

struct Live {
    run: Arc<Running>,
    /// The paired computer it runs for, when it isn't this one's user.
    asker: Option<Asker>,
    /// The files that came with the run, which go with it.
    _files: Option<RunFolder>,
}

/// The paired computer a run is for.
pub(super) struct Asker {
    pub(super) id: InstanceId,
    /// Cancelled when this computer stops the run, so that handing its
    /// output on doesn't wait for a reader that may be gone.
    pub(super) stopped_here: CancellationToken,
}

impl Runs {
    pub(super) fn running(&self, cmd: CommandId) -> bool {
        lock(&self.live).contains_key(&cmd) || lock(&self.copying).contains_key(&cmd)
    }

    /// A run here starts copying its files in. It counts as running until
    /// what this gives back is dropped or the run starts, and Stop cancels
    /// its `stop`.
    pub(super) fn copying(&self, cmd: CommandId) -> Copying {
        let stop = Arc::new(CancellationToken::new());
        lock(&self.copying).insert(cmd, stop.clone());
        Copying {
            runs: self.clone(),
            cmd,
            stop,
        }
    }

    /// A run whose files were copied in starts. Stop finds it in `live`
    /// before it leaves `copying`, and a Stop that came meanwhile stops it.
    pub(super) fn add_copied(
        &self,
        cmd: CommandId,
        run: Running,
        files: RunFolder,
        copying: Copying,
    ) -> Arc<Running> {
        let run = self.add(cmd, run, None, Some(files));
        if copying.stop.is_cancelled() {
            run.stop();
        }
        run
    }

    pub(super) fn add(
        &self,
        cmd: CommandId,
        run: Running,
        asker: Option<Asker>,
        files: Option<RunFolder>,
    ) -> Arc<Running> {
        let run = Arc::new(run);
        let live = Live {
            run: run.clone(),
            asker,
            _files: files,
        };
        lock(&self.live).insert(cmd, live);
        run
    }

    fn remove(&self, cmd: CommandId) {
        // Its files go once the lock is let go: removing them takes a while.
        let gone = lock(&self.live).remove(&cmd);
        drop(gone);
        self.ended.notify_waiters();
    }

    pub(super) fn stop(&self, cmd: CommandId) {
        if let Some(l) = lock(&self.live).get(&cmd) {
            l.stop();
        }
        if let Some(copying) = lock(&self.copying).get(&cmd) {
            copying.cancel();
        }
    }

    pub(super) fn stop_all(&self) {
        let all: Vec<Live> = lock(&self.live).drain().map(|(_, l)| l).collect();
        for l in all {
            l.stop();
        }
        for copying in lock(&self.copying).values() {
            copying.cancel();
        }
    }

    /// The commands running for other computers, each with who asked.
    pub(super) fn asked(&self) -> Vec<(CommandId, InstanceId)> {
        let live = lock(&self.live);
        let asked = live
            .iter()
            .filter_map(|(cmd, l)| Some((*cmd, l.asker.as_ref()?.id)));
        asked.collect()
    }
}

/// A run here while its files are copied in.
pub(super) struct Copying {
    runs: Runs,
    cmd: CommandId,
    pub(super) stop: Arc<CancellationToken>,
}

impl Drop for Copying {
    fn drop(&mut self) {
        // Its own entry only: another run of the command may have begun
        // copying since this one started.
        {
            let mut copying = lock(&self.runs.copying);
            if copying
                .get(&self.cmd)
                .is_some_and(|s| Arc::ptr_eq(s, &self.stop))
            {
                copying.remove(&self.cmd);
            }
        }
        // A run that waits its turn looks again.
        self.runs.ended.notify_waiters();
    }
}

impl Live {
    fn stop(&self) {
        if let Some(asker) = &self.asker {
            asker.stopped_here.cancel();
        }
        self.run.stop();
    }
}

impl Core {
    /// Shows what a started command prints until it ends. `each` sees every
    /// event first, and `ended` says how it went.
    pub(super) fn follow(
        &self,
        cmd: CommandId,
        rx: Receiver<CommandOutput>,
        each: impl FnMut(&CommandOutput) + Send + 'static,
        ended: impl FnOnce(&StateHandle, &RunStatus) + Send + 'static,
    ) {
        self.follow_into(cmd, cmd, rx, each, ended);
    }

    /// A chain shares one output panel across all of its steps. Only
    /// the chain itself finishes that panel.
    pub(super) fn follow_into(
        &self,
        cmd: CommandId,
        panel: CommandId,
        rx: Receiver<CommandOutput>,
        mut each: impl FnMut(&CommandOutput) + Send + 'static,
        ended: impl FnOnce(&StateHandle, &RunStatus) + Send + 'static,
    ) {
        let (ui, runs) = (self.ui.clone(), self.runs.clone());
        std::thread::spawn(move || {
            for out in rx {
                each(&out);
                let status = match out {
                    CommandOutput::Line { stderr, text, .. } => {
                        ui.update(|s| {
                            if let Some(r) = s.command_runs.get_mut(&panel) {
                                r.push(OutputLine { stderr, text });
                            }
                        });
                        continue;
                    }
                    CommandOutput::Exited(code) => RunStatus::Exited(code),
                    CommandOutput::Failed(e) => RunStatus::Failed(e),
                };
                runs.remove(cmd);
                ended(&ui, &status);
                if cmd != panel {
                    break;
                }
                ui.update(|s| {
                    if let Some(r) = s.command_runs.get_mut(&cmd) {
                        r.status = status;
                    }
                });
                break;
            }
        });
    }

    pub(super) fn stop_command(&self, cmd: CommandId) {
        self.runs.stop(cmd);
    }
}
