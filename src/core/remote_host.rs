//! Running a command here because a paired computer asked (`RunRemote`).
//! Only what `remote_commands` allows that computer runs, with the stored
//! text. The run shows on this computer like one its own user started, with
//! who asked, and that user can stop it. A chain goes by the same checks and
//! takes its turn the same way, and then runs as `remote_chain` has it.

use super::remote_checks::{Allowed, Asker};
use super::state::{CommandRun, RunStatus};
use super::{Approval, Core, runs};
use crate::command_inputs;
use crate::commands::{self, CommandOutput};
use crate::net::{Refusal, RemoteRun, RemoteRunRequest};
use crate::protocol::RunOf;
use crate::run_files::RunFolder;
use crate::units;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
use tracing::info;

/// How many lines a command may be ahead of the computer reading them.
/// Past that it waits to print, so a slow reader costs no memory here.
pub(super) const LINES_AHEAD: usize = 64;

impl Core {
    /// Answered from a task of its own: the command may have to wait its
    /// turn, and the other network events mustn't wait with it.
    pub(super) fn run_for_peer(&self, ask: RemoteRunRequest) {
        let core = self.clone();
        tokio::spawn(async move {
            let RemoteRunRequest {
                peer,
                peer_name,
                run,
                files,
                mut reply,
            } = ask;
            let who = Asker {
                id: peer,
                name: &peer_name,
            };
            let started = tokio::select! {
                biased;
                _ = reply.closed() => return,
                s = core.start_for(&who, &run, files) => s,
            };
            if let Err(refusal) = &started {
                let ours = &refusal.ours;
                core.ui.warn(format!("Turned away {peer_name}: {ours}"));
            }
            // A run nobody takes is dropped here, which stops it.
            let _ = reply.send(started.map_err(|r| r.theirs));
        });
    }

    /// Starts the command once no other run of it is under way.
    async fn start_for(
        &self,
        who: &Asker<'_>,
        run: &RunOf,
        mut files: Option<RunFolder>,
    ) -> Result<RemoteRun, Refusal> {
        let mut approved: Option<Arc<Approval>> = None;
        loop {
            // Listening before looking, so a run that ends in between
            // isn't missed.
            let ended = self.runs.ended.notified();
            tokio::pin!(ended);
            ended.as_mut().enable();
            {
                let _starting = self.runs.starting.lock().await;
                // Read again each turn: its user may have changed it since.
                let allowed = self.allowed(who, run).await?;
                if let Some(shown) = &approved
                    && !shown.unchanged(&allowed.project, &allowed.command)
                {
                    return Err(super::approval::changed());
                }
                self.folder_for(&allowed, &run.inputs, &mut files)?;
                let env = allowed.values(&run.inputs, files.as_ref())?;
                if !self.runs.running(run.command) {
                    if crate::remote_commands::gated(&allowed.command) && approved.is_none() {
                        let mut request =
                            Approval::new(who.id, who.name, &allowed.project, &allowed.command);
                        request.inputs = run.inputs.clone();
                        if let Some(f) = &files {
                            request.files = f
                                .files()
                                .iter()
                                .map(|file| format!("{} ({} bytes)", file.name, file.size))
                                .collect();
                        }
                        // Do not hold the global start lock while someone reads.
                        drop(_starting);
                        let request = Arc::new(request);
                        self.approve(request.clone()).await?;
                        approved = Some(request);
                        continue;
                    }
                    return match env {
                        Some(env) => self.start(who, allowed, env, files),
                        None => Ok(self.start_chain(
                            who,
                            allowed,
                            approved.is_some(),
                            &run.inputs,
                            files,
                        )),
                    };
                }
            }
            ended.await;
        }
    }

    /// Nothing here waits, so a run that started is always listed.
    fn start(
        &self,
        who: &Asker<'_>,
        job: Allowed,
        env: Vec<(String, String)>,
        files: Option<RunFolder>,
    ) -> Result<RemoteRun, Refusal> {
        let Allowed {
            command,
            project,
            cwd,
            me,
            ..
        } = job;
        let finished = self.shared.run_events.started(project.id, &command);
        let record = super::PastRun::here(
            project.id,
            command.id,
            format!("Requested by {}", who.name),
            &env,
            files.as_ref(),
        );
        let (cmd, label, project) = (command.id, command.label.clone(), project.name);
        let (tx, rx) = std::sync::mpsc::sync_channel(LINES_AHEAD);
        let running = commands::run(&command.line, &cwd, &command.environment(env.clone()), tx)
            .map_err(|e| Refusal {
                theirs: format!("`{label}` could not start on {me}: {e:#}"),
                ours: format!("it asked to run `{label}`, which could not start: {e:#}"),
            })?;
        let shown = CommandRun::started(Some(who.name.to_string()));
        let clock = shown.clock.clone();
        let record = record.track(&self.ui, &clock);
        let stopped_here = CancellationToken::new();
        let asker = runs::Asker {
            id: who.id,
            stopped_here: stopped_here.clone(),
        };
        // Said before the folder goes into the run, which keeps it.
        let with = files_said(who, files.as_ref());
        let running = self.runs.add(cmd, running, Some(asker), files);
        let asker = who.name.to_string();
        self.ui.update(|s| {
            s.command_runs.insert(cmd, shown);
        });
        // Names only: the values can be anything, secrets included.
        let asked: Vec<&str> = env
            .iter()
            .map(|(var, _)| var.strip_prefix(command_inputs::PREFIX).unwrap_or(var))
            .collect();
        info!(
            "running `{label}` in `{project}` for {asker}, with values for [{}]",
            asked.join(", ")
        );
        let (to_asker, output) = tokio::sync::mpsc::channel(LINES_AHEAD);
        let stop = CancellationToken::new();
        let stopped = stop.clone();
        tokio::spawn(async move {
            stopped.cancelled().await;
            // Does nothing once the command has ended.
            running.stop();
        });
        let shown = runs::Shown {
            cmd,
            record,
            chain: None,
        };
        self.follow(
            shown,
            rx,
            move |out: &CommandOutput| {
                // An asker that left is no reason to stop reading: the
                // command is being stopped, and this computer still shows it.
                let _ = to_asker.blocking_send(out.clone());
            },
            move |ui, status| {
                finished(status, clock.read());
                match status {
                    RunStatus::Exited(Some(code)) => ui.info(format!(
                        "{asker} ran `{label}` in `{project}`{with}: exit code {code}."
                    )),
                    RunStatus::Exited(None) => ui.info(format!(
                        "`{label}`, which {asker} ran in `{project}`, was stopped."
                    )),
                    RunStatus::Failed(e) => ui.error(format!(
                        "`{label}`, which {asker} ran in `{project}`, failed: {e}"
                    )),
                    RunStatus::Running => {}
                }
            },
        );
        Ok(RemoteRun {
            output,
            stop: stop.drop_guard(),
            stopped_here,
        })
    }
}

/// " with 3 files (2.1 MB)" when some came with a run `who` asked for. How
/// many and how much, never their names: those can say as much as a value
/// can.
pub(super) fn files_said(who: &Asker<'_>, files: Option<&RunFolder>) -> String {
    let came = files.map(|f| (f.files().len(), f.bytes()));
    let Some((n, bytes)) = came.filter(|(n, _)| *n > 0) else {
        return String::new();
    };
    info!(
        "{} sent {n} files for a run, {}",
        who.name,
        units::size(bytes)
    );
    format!(
        " with {} ({})",
        super::net_events::files_word(n as u64),
        units::size(bytes)
    )
}
