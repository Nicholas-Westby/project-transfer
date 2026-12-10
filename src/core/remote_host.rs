//! Running a command here because a paired computer asked (`RunRemote`).
//! Only what `remote_commands` allows that computer runs, with the stored
//! text. The run shows on this computer like one its own user started, with
//! who asked, and that user can stop it.

use super::state::{CommandRun, RunStatus};
use super::{Core, runs};
use crate::command_inputs;
use crate::commands::{self, CommandOutput};
use crate::input_types;
use crate::model::{Command, CommandId, InstanceId, ProjectId};
use crate::net::{Refusal, RemoteRun, RemoteRunRequest};
use crate::remote_commands::{self, MAX_INPUT_BYTES};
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
                mut reply,
            } = ask;
            let who = Asker {
                id: peer,
                name: &peer_name,
            };
            let started = tokio::select! {
                s = core.start_for(&who, project, command, &inputs) => s,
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
                let job = self.job_for(who, project, cmd, inputs).await?;
                if !self.runs.running(cmd) {
                    return self.start(who, cmd, job);
                }
            }
            ended.await;
        }
    }

    /// What to run for `who`, or why not, before anything starts.
    async fn job_for(
        &self,
        who: &Asker<'_>,
        project: ProjectId,
        cmd: CommandId,
        inputs: &[(String, String)],
    ) -> Result<Job, Refusal> {
        let me = self.shared.settings.read().await.name.clone();
        let all = self.shared.projects.read().await;
        // One answer whether it doesn't exist or isn't this computer's to
        // run, so asking around tells nothing about the commands here.
        let Some((p, c)) = remote_commands::to_run(&all, project, cmd, who.id) else {
            return Err(Refusal {
                theirs: format!(
                    "{me} doesn't run that command for this computer. On {me}, edit the \
                     command and tick this computer under Remote runs."
                ),
                ours: "it asked to run a command you don't run for it. Tick it under Remote \
                       runs in that command's editor if you meant to."
                    .into(),
            });
        };
        let label = &c.label;
        // Asked for as a run by a version that doesn't know it copies
        // files: a newer one pulls instead (`net::offer`).
        if remote_commands::builtin(c).is_some() {
            return Err(Refusal {
                theirs: format!(
                    "`{label}` on {me} copies files and runs nothing. Update Project Transfer \
                     on this computer to use it."
                ),
                ours: format!(
                    "it asked to run `{label}`, which copies files and runs nothing. Its \
                     version of Project Transfer is older: update it there."
                ),
            });
        }
        let primary = p.folders.iter().find(|f| f.id == p.primary);
        let Some(cwd) = primary.and_then(|f| f.local_path.clone()) else {
            return Err(Refusal {
                theirs: format!(
                    "`{label}` can't run on {me} yet: the primary folder of `{}` isn't set up \
                     there.",
                    p.name
                ),
                ours: format!(
                    "it asked to run `{label}`, but `{}` has no primary folder on this \
                     computer. Choose one, then it can.",
                    p.name
                ),
            });
        };
        if let Some((var, _)) = inputs.iter().find(|(_, v)| v.len() > MAX_INPUT_BYTES) {
            let name = var.strip_prefix(command_inputs::PREFIX).unwrap_or(var);
            return Err(Refusal::same(format!(
                "`{label}` did not run: the value for {name} is over 16 KiB."
            )));
        }
        let env = command_inputs::values_for(&c.line, inputs).map_err(|missing| {
            Refusal::same(format!(
                "`{label}` did not run: it needs a value for {}.",
                missing.label
            ))
        })?;
        // The asking computer checks too, to say so sooner; only this
        // check decides, from this computer's own copy of the types.
        if let Some(why) = input_types::refusal(&c.input_types, &c.line, &env, Some(&cwd)) {
            return Err(Refusal::same(format!("`{label}` did not run: {why}")));
        }
        Ok(Job {
            command: c.clone(),
            project: p.name.clone(),
            cwd,
            env,
            me,
        })
    }

    /// Nothing here waits, so a run that started is always listed.
    fn start(&self, who: &Asker<'_>, cmd: CommandId, job: Job) -> Result<RemoteRun, Refusal> {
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
        let running = self.runs.add(cmd, running, Some(asker));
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
                    "{asker} ran `{label}` in `{project}`: exit code {code}."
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

/// The paired computer asking.
struct Asker<'a> {
    id: InstanceId,
    name: &'a str,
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
