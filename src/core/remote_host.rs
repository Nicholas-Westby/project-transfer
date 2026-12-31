//! Running a command here because a paired computer asked (`RunRemote`).
//! Only what `remote_commands` allows that computer runs, with the stored
//! text. The run shows on this computer like one its own user started, with
//! who asked, and that user can stop it. A chain goes by the same checks and
//! takes its turn the same way, and then runs as `remote_chain` has it.

use super::history_files::{Files, PastFile, Seen};
use super::remote_checks::{Allowed, Asker};
use super::run_clock::timed;
use super::state::{CommandRun, RunStatus};
use super::{Approval, Core, runs};
use crate::command_inputs;
use crate::commands::{self, CommandOutput, for_asker};
use crate::net::{Refusal, RemoteRun, RemoteRunRequest};
use crate::protocol::RunOf;
use crate::run_files::RunFolder;
use crate::units;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
use tracing::info;

/// How many lines may be on their way to the computer that asked for them.
/// What a command prints beyond that waits in `commands::ahead`.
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
            if let Err(Refusal {
                ours: Some(ours), ..
            }) = &started
            {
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
        let mut approved: Option<(Arc<Approval>, Seen)> = None;
        let mut read = None;
        loop {
            // Listening before looking, so a run that ends in between
            // isn't missed.
            let ended = self.runs.ended.notified();
            tokio::pin!(ended);
            ended.as_mut().enable();
            {
                let starting = self.shared.starts.gate.lock().await;
                // Read again each turn: its user may have changed it since.
                let allowed = self.allowed(who, run).await?;
                let steps = allowed.steps.as_ref();
                if let Some((shown, _)) = &approved
                    && !shown.unchanged(&allowed.project, &allowed.command, steps)
                {
                    return Err(super::approval::changed());
                }
                self.folder_for(&allowed, &run.inputs, &mut files)?;
                let env = allowed.values(&run.inputs, files.as_ref())?;
                if !self.runs.running(run.command) {
                    if crate::remote_commands::gated(&allowed.command) && approved.is_none() {
                        let (p, c) = (&allowed.project, &allowed.command);
                        let mut request = Approval::new(who.id, who.name, p, c).with_steps(steps);
                        request.supply(&run.inputs, files.as_ref());
                        // Do not hold the global start lock while someone reads.
                        drop(starting);
                        let request = Arc::new(request);
                        let seen = self.approve(request.clone()).await?;
                        approved = Some((request, seen));
                        continue;
                    }
                    let Some(env) = env else {
                        let seen = approved.map(|(_, seen)| seen);
                        return Ok(self.start_chain(who, allowed, seen, &run.inputs, files));
                    };
                    let mut past = read.take().unwrap_or_else(|| {
                        let seen = approved.as_ref().map(|(_, seen)| seen.as_slice());
                        Files::sent(files.as_ref(), seen.unwrap_or_default())
                    });
                    if !past.unread.is_empty() {
                        // Nor while the disk is read: every start waits for it.
                        drop(starting);
                        past.keep(&self.ui).await;
                        read = Some(past);
                        continue;
                    }
                    return self.start(who, allowed, env, files, past.listed);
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
        past: Vec<PastFile>,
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
        )
        .with_files(past);
        let id = project.id;
        let (cmd, label, project) = (command.id, command.label.clone(), project.name);
        let (tx, rx) = commands::ahead();
        let given = self.environment(&command, env.clone());
        let running = self.launch(&command, &cwd, &given, tx, false);
        let running = running.map_err(|e| Refusal {
            theirs: format!("`{label}` could not start on {me}: {}", for_asker(&e)),
            ours: Some(format!(
                "it asked to run `{label}`, which could not start: {e:#}"
            )),
        })?;
        let shown = CommandRun::started(Some(who.name.to_string()));
        let clock = shown.clock.clone();
        let record = record.track(&self.ui, &clock);
        let stopped_here = CancellationToken::new();
        let asker = runs::Asker {
            id: who.id,
            project: id,
            stopped_here: stopped_here.clone(),
        };
        // Said before the folder goes into the run, which keeps it.
        let with = files_said(who, files.as_ref());
        let running = self.add_run(id, cmd, running, Some(asker), files);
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
                let took = clock.read();
                finished(status, took);
                let [within, after] = timed(took);
                match status {
                    RunStatus::Exited(Some(code)) => ui.info(format!(
                        "{asker} ran `{label}` in `{project}`{with}: exit code {code}{within}."
                    )),
                    RunStatus::Exited(None) => ui.info(format!(
                        "`{label}`, which {asker} ran in `{project}`, was stopped{after}."
                    )),
                    RunStatus::Failed(e) => ui.error(format!(
                        "`{label}`, which {asker} ran in `{project}`, failed{after}: {e}"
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
