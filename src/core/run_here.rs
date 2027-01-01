//! Running one of this computer's commands for its own user: checked, the
//! files chosen for it copied in, and started.

use super::Core;
use super::commands::live_command;
use super::history_files::Files;
use super::pull_files::{Not, not_for};
use super::run_clock::timed;
use super::run_files_here::with_files;
use super::runs::{Reservation, Shown};
use super::state::{CommandRun, RunStatus};
use crate::command_inputs;
use crate::commands;
use crate::input_types;
use crate::model::{Command, CommandId, ProjectId};
use crate::run_files::{self, RunFolder};
use crate::transfer::projects::update_projects;
use anyhow::{Context, bail};
use std::path::PathBuf;

/// The files its user chose for each input that takes some.
type Chosen = Vec<(String, Vec<PathBuf>)>;

/// What a run here needs, read while no other start of it can begin.
struct Ready {
    command: Command,
    cwd: PathBuf,
    /// The project's name.
    project: String,
}

impl Core {
    pub(super) async fn run_command(
        &self,
        id: ProjectId,
        cmd: CommandId,
        confirmed: Option<String>,
        values: Vec<(String, String)>,
        files: Chosen,
    ) -> anyhow::Result<()> {
        let starting = self.shared.starts.gate.lock().await;
        if self.runs.running(cmd) {
            bail!("That command is already running. Stop it first to run it again.");
        }
        let ready = self.ready(id, cmd, confirmed.as_deref()).await?;
        let inputs = run_files::file_inputs(&ready.command.line, &ready.command.input_types);
        if inputs.is_empty() {
            return self
                .start_here(id, cmd, ready, values, None)
                .await
                .map(drop);
        }
        // Copying takes as long as the disk does, so it goes on in a task of
        // its own: the window's other actions, Stop among them, don't wait.
        let copying = self.runs.reserve(cmd, None);
        drop(starting);
        let core = self.clone();
        tokio::spawn(async move {
            let label = ready.command.label.clone();
            let copied = core
                .files_here(cmd, &ready.command, &files, &copying.stop)
                .await;
            // Read before the lock below, which every other start waits for.
            let folder = copied.as_ref().ok().and_then(Option::as_ref);
            let mut past = folder.map(|f| Files::chosen(f, &files)).unwrap_or_default();
            past.keep(&core.ui).await;
            let started = async {
                let _starting = core.shared.starts.gate.lock().await;
                let Some(folder) = copied? else {
                    return Ok(false);
                };
                // Read again: its user may have changed it meanwhile, and
                // the paths in `folder` were made for the inputs it had.
                let now = core.ready(id, cmd, confirmed.as_deref()).await?;
                let same = commands::command_hash(&now.command)
                    == commands::command_hash(&ready.command)
                    && run_files::file_inputs(&now.command.line, &now.command.input_types)
                        == inputs;
                if !same {
                    bail!(
                        "`{label}` changed while its files were copied, so it did not run. Run \
                         it again."
                    );
                }
                core.start_here(id, cmd, now, values, Some((folder, copying, past)))
                    .await
            };
            let status = match started.await {
                Ok(true) => return,
                Ok(false) => {
                    core.ui.info(format!("`{label}` was stopped."));
                    RunStatus::Exited(None)
                }
                Err(e) => {
                    let why = format!("{e:#}");
                    core.ui.error(why.clone());
                    RunStatus::Failed(why)
                }
            };
            // Only the row of this run: one that never got as far as
            // copying leaves the last run's as it was.
            core.ui.update(|s| {
                if let Some(r) = s.command_runs.get_mut(&cmd)
                    && r.status == RunStatus::Running
                {
                    (r.status, r.sending) = (status, None);
                }
            });
        });
        Ok(())
    }

    /// The command, where it runs, and that it may run here as its user
    /// confirmed it: `confirmed` is the hash of the text the run sheet showed.
    async fn ready(
        &self,
        id: ProjectId,
        cmd: CommandId,
        confirmed: Option<&str>,
    ) -> anyhow::Result<Ready> {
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
            let Some(cwd) = super::launch::folder_for(p, c) else {
                bail!(
                    "Choose where the primary folder of `{}` is on this computer, then run \
                     the command again.",
                    p.name
                );
            };
            (c.clone(), cwd, p.name.clone())
        };
        // A transfer can change the text between the dialog and this point.
        match confirmed {
            Some(h) if h != commands::command_hash(&command) => bail!(
                "`{}` changed after you confirmed it, so it did not run. Run it again to check \
                 the new text.",
                command.label
            ),
            None if commands::must_confirm(&command) => {
                let why = match commands::needs_confirmation(&command) {
                    true => {
                        "is new or changed on this computer, so it did not run. Run it again to \
                         check its text first."
                    }
                    false => "did not run, as it asks you to confirm each run. Run it again.",
                };
                bail!("`{}` {why}", command.label)
            }
            _ => {}
        }
        self.shared
            .starts
            .check(id, &command)
            .map_err(anyhow::Error::msg)?;
        Ok(Ready {
            command,
            cwd,
            project,
        })
    }

    /// Starts it, with the files copied in for it, and says whether it
    /// did: not when Stop came for it first. The caller holds the lock
    /// that keeps two starts of it apart.
    async fn start_here(
        &self,
        id: ProjectId,
        cmd: CommandId,
        ready: Ready,
        values: Vec<(String, String)>,
        files: Option<(RunFolder, Reservation, Files)>,
    ) -> anyhow::Result<bool> {
        let Ready {
            command,
            cwd,
            project,
        } = ready;
        let (files, past) = match files {
            Some((folder, copying, past)) => (Some((folder, copying)), past.listed),
            None => (None, Vec::new()),
        };
        let values = match &files {
            Some((folder, _)) => with_files(&values, folder),
            None => values,
        };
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
        // The last moment it can be left unstarted.
        if files.as_ref().is_some_and(|(_, c)| c.stop.is_cancelled()) {
            return Ok(false);
        }
        // In place before the first line of output can arrive.
        let shown = CommandRun::started(None);
        let clock = shown.clock.clone();
        self.ui.update(|s| {
            s.command_runs.insert(cmd, shown);
        });
        let (tx, rx) = std::sync::mpsc::channel();
        let record =
            super::PastRun::here(id, cmd, "You".into(), &env, files.as_ref().map(|f| &f.0))
                .with_files(past)
                .track(&self.ui, &clock);
        let env = self.environment(&command, env);
        let running = match self.launch(&command, &cwd, &env, tx, true) {
            Ok(r) => r,
            Err(e) => {
                let why = format!("Could not run `{}`: {e:#}", command.label);
                record.ended(&RunStatus::Failed(why.clone()));
                self.ui.update(|s| {
                    if let Some(r) = s.command_runs.get_mut(&cmd) {
                        r.status = RunStatus::Failed(why.clone());
                    }
                });
                bail!(why);
            }
        };
        match files {
            Some((folder, copying)) => self.add_copied(id, cmd, running, folder, copying),
            None => self.add_run(id, cmd, running, None, None),
        };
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
        let finished = self.shared.run_events.started(id, &command);
        let label = command.label;
        let shown = Shown {
            cmd,
            record,
            chain: None,
        };
        self.follow(
            shown,
            rx,
            |_| {},
            move |ui, status| {
                let took = clock.read();
                finished(status, took);
                let [within, after] = timed(took);
                match status {
                    RunStatus::Exited(Some(code)) => {
                        ui.info(format!("`{label}` finished with exit code {code}{within}."))
                    }
                    RunStatus::Exited(None) => ui.info(format!("`{label}` was stopped{after}.")),
                    RunStatus::Failed(e) => ui.error(format!("`{label}` failed{after}: {e}")),
                    RunStatus::Running => {}
                }
            },
        );
        Ok(true)
    }
}
