//! Running a command here because a paired computer asked (`RunRemote`).
//! Only what `remote_commands` allows that computer runs, with the stored
//! text. The run shows on this computer like one its own user started, with
//! who asked, and that user can stop it.

use super::remote_checks::{Allowed, Asker};
use super::state::{CommandRun, RunStatus};
use super::{Core, runs};
use crate::command_inputs;
use crate::commands::{self, CommandOutput};
use crate::model::{Command, CommandId, ProjectId};
use crate::net::{Refusal, RemoteRun, RemoteRunRequest};
use crate::run_files::RunFolder;
use crate::units;
use std::path::PathBuf;
use tokio_util::sync::CancellationToken;
use tracing::info;

/// How many lines a command may be ahead of the computer reading them.
/// Past that it waits to print, so a slow reader costs no memory here.
const LINES_AHEAD: usize = 64;

impl Core {
    /// Answered from a task of its own: the command may have to wait its
    /// turn, and the other network events mustn't wait with it.
    pub(super) fn run_for_peer(&self, ask: RemoteRunRequest) {
        let core = self.clone();
        tokio::spawn(async move {
            let RemoteRunRequest {
                peer,
                peer_name,
                project,
                command,
                inputs,
                files,
                mut reply,
            } = ask;
            let who = Asker {
                id: peer,
                name: &peer_name,
            };
            let started = tokio::select! {
                s = core.start_for(&who, project, command, &inputs, files) => s,
                // It hung up while the command waited its turn.
                _ = reply.closed() => return,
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
        project: ProjectId,
        cmd: CommandId,
        inputs: &[(String, String)],
        mut files: Option<RunFolder>,
    ) -> Result<RemoteRun, Refusal> {
        loop {
            // Listening before looking, so a run that ends in between
            // isn't missed.
            let ended = self.runs.ended.notified();
            tokio::pin!(ended);
            ended.as_mut().enable();
            {
                let _starting = self.runs.starting.lock().await;
                // Read again each turn: its user may have changed it since.
                let job = self.job_for(who, project, cmd, inputs, &mut files).await?;
                if !self.runs.running(cmd) {
                    return self.start(who, cmd, job, files);
                }
            }
            ended.await;
        }
    }

    /// What to run for `who`, or why not, before anything starts. The
    /// files that came with the run are in `files`, which gets an empty
    /// folder when none came for a command that takes some.
    async fn job_for(
        &self,
        who: &Asker<'_>,
        project: ProjectId,
        cmd: CommandId,
        inputs: &[(String, String)],
        files: &mut Option<RunFolder>,
    ) -> Result<Job, Refusal> {
        let Allowed {
            command,
            project,
            cwd,
            me,
        } = self.allowed(who, project, cmd).await?;
        self.folder_for(&command, inputs, files, &me)?;
        let env = self.values_for_run(&command, inputs, files.as_ref(), &cwd)?;
        Ok(Job {
            command,
            project,
            cwd,
            env,
            me,
        })
    }

    /// Nothing here waits, so a run that started is always listed.
    fn start(
        &self,
        who: &Asker<'_>,
        cmd: CommandId,
        job: Job,
        files: Option<RunFolder>,
    ) -> Result<RemoteRun, Refusal> {
        let Job {
            command,
            project,
            cwd,
            env,
            me,
        } = job;
        let label = command.label;
        let (tx, rx) = std::sync::mpsc::sync_channel(LINES_AHEAD);
        let running = commands::run(&command.line, &cwd, &env, tx).map_err(|e| Refusal {
            theirs: format!("`{label}` could not start on {me}: {e:#}"),
            ours: format!("it asked to run `{label}`, which could not start: {e:#}"),
        })?;
        let stopped_here = CancellationToken::new();
        let asker = runs::Asker {
            id: who.id,
            stopped_here: stopped_here.clone(),
        };
        // Said before the folder goes into the run, which keeps it.
        let came = files.as_ref().map(|f| (f.files().len(), f.bytes()));
        let running = self.runs.add(cmd, running, Some(asker), files);
        let asker = who.name.to_string();
        self.ui.update(|s| {
            s.command_runs
                .insert(cmd, CommandRun::started(Some(asker.clone())));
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
        // How many and how much, never their names: those can say as much
        // as a value can.
        let with = match came {
            Some((n, bytes)) if n > 0 => {
                info!("{asker} sent {n} files for it, {}", units::size(bytes));
                format!(
                    " with {} ({})",
                    super::net_events::files_word(n as u64),
                    units::size(bytes)
                )
            }
            _ => String::new(),
        };
        let (to_asker, output) = tokio::sync::mpsc::channel(LINES_AHEAD);
        let stop = CancellationToken::new();
        let stopped = stop.clone();
        tokio::spawn(async move {
            stopped.cancelled().await;
            // Does nothing once the command has ended.
            running.stop();
        });
        self.follow(
            cmd,
            rx,
            move |out: &CommandOutput| {
                // An asker that left is no reason to stop reading: the
                // command is being stopped, and this computer still shows it.
                let _ = to_asker.blocking_send(out.clone());
            },
            move |ui, status| match status {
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
            },
        );
        Ok(RemoteRun {
            output,
            stop: stop.drop_guard(),
            stopped_here,
        })
    }
}

/// A command ready to start for another computer.
struct Job {
    command: Command,
    project: String,
    cwd: PathBuf,
    env: Vec<(String, String)>,
    /// This computer's name, for what the asker is told.
    me: String,
}
