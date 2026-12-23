//! Running a project's commands here and collecting their output for the UI.
//! Output goes only to the UI, never to the log.

use super::state::{OutputLine, RunStatus, StateHandle};
use super::{Core, RunClock, lock};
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
    /// Runs here with no process of their own: those whose files are still
    /// being copied in, and the chains, whose steps run one at a time.
    reserved: Arc<Mutex<HashMap<CommandId, Reserved>>>,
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

#[derive(Clone)]
struct Reserved {
    stop: Arc<CancellationToken>,
    asker: Option<Asker>,
}

/// The paired computer a run is for.
#[derive(Clone)]
pub(super) struct Asker {
    pub(super) id: InstanceId,
    /// Cancelled when this computer stops the run, so that handing its
    /// output on doesn't wait for a reader that may be gone.
    pub(super) stopped_here: CancellationToken,
}

impl Runs {
    pub(super) fn running(&self, cmd: CommandId) -> bool {
        lock(&self.live).contains_key(&cmd) || lock(&self.reserved).contains_key(&cmd)
    }

    /// A run here starts copying its files in, or a chain starts, for
    /// `asker` unless it is for this computer's user. It counts as running
    /// until what this gives back is dropped, and Stop cancels its `stop`.
    pub(super) fn reserve(&self, cmd: CommandId, asker: Option<Asker>) -> Reservation {
        let stop = Arc::new(CancellationToken::new());
        let reserved = Reserved {
            stop: stop.clone(),
            asker,
        };
        lock(&self.reserved).insert(cmd, reserved);
        Reservation {
            runs: self.clone(),
            cmd,
            stop,
        }
    }

    /// A run whose files were copied in starts. Stop finds it in `live`
    /// before it leaves `reserved`, and a Stop that came meanwhile stops it.
    pub(super) fn add_copied(
        &self,
        cmd: CommandId,
        run: Running,
        files: RunFolder,
        copying: Reservation,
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
        if let Some(r) = lock(&self.reserved).get(&cmd) {
            r.stop();
        }
    }

    pub(super) fn stop_all(&self) {
        let all: Vec<Live> = lock(&self.live).drain().map(|(_, l)| l).collect();
        for l in all {
            l.stop();
        }
        for r in lock(&self.reserved).values() {
            r.stop();
        }
    }

    /// The commands running for other computers, each with who asked.
    pub(super) fn asked(&self) -> Vec<(CommandId, InstanceId)> {
        let asker = |a: &Option<Asker>| a.as_ref().map(|a| a.id);
        let live = lock(&self.live);
        let live = live.iter().map(|(cmd, l)| (*cmd, asker(&l.asker)));
        let mut asked: Vec<_> = live.collect();
        let reserved = lock(&self.reserved);
        asked.extend(reserved.iter().map(|(cmd, r)| (*cmd, asker(&r.asker))));
        asked
            .into_iter()
            .filter_map(|(cmd, who)| Some((cmd, who?)))
            .collect()
    }
}

/// A run here with no process of its own, for as long as this is kept.
pub(super) struct Reservation {
    runs: Runs,
    cmd: CommandId,
    pub(super) stop: Arc<CancellationToken>,
}

impl Drop for Reservation {
    fn drop(&mut self) {
        // Its own entry only: another run of the command may have begun
        // copying since this one started.
        {
            let mut reserved = lock(&self.runs.reserved);
            if reserved
                .get(&self.cmd)
                .is_some_and(|r| Arc::ptr_eq(&r.stop, &self.stop))
            {
                reserved.remove(&self.cmd);
            }
        }
        // A run that waits its turn looks again.
        self.runs.ended.notify_waiters();
    }
}

impl Reserved {
    fn stop(&self) {
        if let Some(asker) = &self.asker {
            asker.stopped_here.cancel();
        }
        self.stop.cancel();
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
    /// Shows what a started command prints until it ends, with `clock`
    /// counting how long that takes. `each` sees every event first, and
    /// `ended` says how it went.
    pub(super) fn follow(
        &self,
        cmd: CommandId,
        clock: RunClock,
        rx: Receiver<CommandOutput>,
        each: impl FnMut(&CommandOutput) + Send + 'static,
        ended: impl FnOnce(&StateHandle, &RunStatus) + Send + 'static,
    ) {
        self.follow_into((cmd, cmd), clock, rx, each, ended);
    }

    /// A chain shares one output panel across all of its steps, so what
    /// runs and whose panel shows it are two. Only the chain itself
    /// finishes that panel.
    pub(super) fn follow_into(
        &self,
        (cmd, panel): (CommandId, CommandId),
        clock: RunClock,
        rx: Receiver<CommandOutput>,
        mut each: impl FnMut(&CommandOutput) + Send + 'static,
        ended: impl FnOnce(&StateHandle, &RunStatus) + Send + 'static,
    ) {
        let (ui, runs) = (self.ui.clone(), self.runs.clone());
        let live = lock(&runs.live).get(&cmd).map(|l| l.run.clone());
        if let Some(run) = live {
            clock.start_at(run.started);
            ui.update(|s| {
                if let Some(r) = s.command_runs.get_mut(&panel) {
                    r.input = run.input.clone();
                }
            });
        }
        std::thread::spawn(move || {
            let mut continued = false;
            for out in rx {
                each(&out);
                let status = match out {
                    CommandOutput::Line { stderr, text, open } => {
                        ui.update(|s| {
                            if let Some(r) = s.command_runs.get_mut(&panel) {
                                if continued
                                    && let Some(last) = r.lines.last_mut()
                                    && last.stderr == stderr
                                    && last.text.len() + text.len() <= crate::commands::MAX_LINE
                                {
                                    last.text.push_str(&text);
                                } else {
                                    r.push(OutputLine { stderr, text });
                                }
                                continued = open;
                            }
                        });
                        continue;
                    }
                    CommandOutput::At { .. } | CommandOutput::Step { .. } => continue,
                    CommandOutput::Exited { code, took } => {
                        clock.end(Some(took));
                        RunStatus::Exited(code)
                    }
                    CommandOutput::Failed(e) => {
                        clock.end(None);
                        RunStatus::Failed(e)
                    }
                };
                ui.update(|s| {
                    if let Some(r) = s.command_runs.get_mut(&panel) {
                        r.input = None;
                        if cmd == panel {
                            r.status = status.clone();
                        }
                    }
                });
                runs.remove(cmd);
                ended(&ui, &status);
                break;
            }
        });
    }

    pub(super) fn stop_command(&self, cmd: CommandId) {
        self.runs.stop(cmd);
    }
}
