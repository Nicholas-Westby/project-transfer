//! Running a project's commands here and collecting their output for the UI.
//! Output goes only to the UI, never to the log.

use super::commands::live_command;
use super::pull_files::{Not, not_for};
use super::state::{CommandRun, OutputLine, RunStatus, StateHandle};
use super::{Core, lock};
use crate::command_inputs;
use crate::commands::{self, CommandOutput, Running};
use crate::input_types;
use crate::model::{CommandId, InstanceId, ProjectId};
use crate::transfer::projects::update_projects;
use anyhow::{Context, bail};
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

/// The commands running here: one run of each at a time, whoever asked.
#[derive(Clone, Default)]
pub(super) struct Runs {
    live: Arc<Mutex<HashMap<CommandId, Live>>>,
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
        lock(&self.live).contains_key(&cmd)
    }

    pub(super) fn add(&self, cmd: CommandId, run: Running, asker: Option<Asker>) -> Arc<Running> {
        let run = Arc::new(run);
        let live = Live {
            run: run.clone(),
            asker,
        };
        lock(&self.live).insert(cmd, live);
        run
    }

    fn remove(&self, cmd: CommandId) {
        lock(&self.live).remove(&cmd);
        self.ended.notify_waiters();
    }

    pub(super) fn stop(&self, cmd: CommandId) {
        if let Some(l) = lock(&self.live).get(&cmd) {
            l.stop();
        }
    }

    pub(super) fn stop_all(&self) {
        for (_, l) in lock(&self.live).drain() {
            l.stop();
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

impl Live {
    fn stop(&self) {
        if let Some(asker) = &self.asker {
            asker.stopped_here.cancel();
        }
        self.run.stop();
    }
}

impl Core {
    pub(super) async fn run_command(
        &self,
        id: ProjectId,
        cmd: CommandId,
        confirmed: Option<String>,
        values: Vec<(String, String)>,
    ) -> anyhow::Result<()> {
        let _starting = self.runs.starting.clone().lock_owned().await;
        if self.runs.running(cmd) {
            bail!("That command is already running. Stop it first to run it again.");
        }
        let (command, cwd, project) = {
            let all = self.shared.projects.read().await;
            let p = all
                .iter()
                .find(|p| p.id == id)
                .context("That project is no longer on this computer.")?;
            let c = p
                .commands
                .iter()
                .find(|c| c.id == cmd && !c.deleted)
                .context("That command no longer exists.")?;
            if let Some(why) = not_for(c, Not::Run) {
                bail!(why);
            }
            let primary = p.folders.iter().find(|f| f.id == p.primary);
            let Some(cwd) = primary.and_then(|f| f.local_path.clone()) else {
                bail!(
                    "Choose where the primary folder of `{}` is on this computer, then run \
                     the command again.",
                    p.name
                );
            };
            (c.clone(), cwd, p.name.clone())
        };
        // A transfer can change the text between the dialog and this point.
        match &confirmed {
            Some(h) if *h != commands::command_hash(&command) => bail!(
                "`{}` changed after you confirmed it, so it did not run. Run it again to check \
                 the new text.",
                command.label
            ),
            None if commands::must_confirm(&command) => bail!(
                "`{}` is new or changed on this computer, so it did not run. Run it again to \
                 check its text first.",
                command.label
            ),
            _ => {}
        }
        // Read from the stored text, so a value can't be skipped by a sheet
        // drawn from an older one.
        let env = match command_inputs::values_for(&command.line, &values) {
            Ok(env) => env,
            Err(missing) => bail!(
                "`{}` did not run: it needs a value for {}. Run it again and fill it in.",
                command.label,
                missing.label
            ),
        };
        // Checked here whatever the sheet checked: this is what runs. The
        // words name the input and its type, never the value.
        let types = &command.input_types;
        if let Some(why) = input_types::refusal(types, &command.line, &env, Some(&cwd)) {
            bail!("`{}` did not run: {why}", command.label);
        }
        // In place before the first line of output can arrive.
        self.ui.update(|s| {
            s.command_runs.insert(cmd, CommandRun::started(None));
        });
        let (tx, rx) = std::sync::mpsc::channel();
        let running = match commands::run(&command.line, &cwd, &env, tx) {
            Ok(r) => r,
            Err(e) => {
                let why = format!("Could not run `{}`: {e:#}", command.label);
                self.ui.update(|s| {
                    if let Some(r) = s.command_runs.get_mut(&cmd) {
                        r.status = RunStatus::Failed(why.clone());
                    }
                });
                bail!(why);
            }
        };
        self.runs.add(cmd, running, None);
        let hash = commands::command_hash(&command);
        let saved = update_projects(&self.shared, |all| {
            let p = all
                .iter_mut()
                .find(|p| p.id == id)
                .ok_or("The project was removed.")?;
            live_command(p, cmd)?.last_run_hash = Some(hash);
            Ok(())
        })
        .await;
        if let Err(e) = saved {
            self.ui.warn(format!(
                "Could not record that `{}` ran ({e:#}); it asks for confirmation again next time.",
                command.label
            ));
        }
        self.sync_projects().await;
        // Names only: the values can be anything, secrets included.
        let asked: Vec<String> = command_inputs::inputs(&command.line)
            .into_iter()
            .map(|i| i.label)
            .collect();
        let with = match asked.is_empty() {
            true => String::new(),
            false => format!(" with what you entered for {}", asked.join(", ")),
        };
        self.ui
            .info(format!("Running `{}` in `{project}`{with}.", command.label));
        let label = command.label;
        self.follow(
            cmd,
            rx,
            |_| {},
            move |ui, status| match status {
                RunStatus::Exited(Some(code)) => {
                    ui.info(format!("`{label}` finished with exit code {code}."))
                }
                RunStatus::Exited(None) => ui.info(format!("`{label}` was stopped.")),
                RunStatus::Failed(e) => ui.error(format!("`{label}` failed: {e}")),
                RunStatus::Running => {}
            },
        );
        Ok(())
    }

    /// Shows what a started command prints until it ends. `each` sees every
    /// event first, and `ended` says how it went.
    pub(super) fn follow(
        &self,
        cmd: CommandId,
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
                            if let Some(r) = s.command_runs.get_mut(&cmd) {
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
