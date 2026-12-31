//! Asking a paired computer to run a command it keeps for this one, and
//! reading what the command prints. The other computer decides whether it
//! runs; this side only names the command and gives values for its inputs.

use super::history_files::Files;
use super::run_clock::timed;
use super::state::{CommandRun, RunStatus};
use super::{Core, lock};
use crate::model::{CommandId, InstanceId, ProjectId};
use crate::net::{Connection, NotApproved, RunEnd, RunEvent, TooSoon, why_not};
use crate::protocol::{Request, Response, RunOf};
use crate::run_files::Local;
use anyhow::{Context, bail};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

/// A transfer can put the same command ID in two different projects.
pub(super) type Key = (InstanceId, ProjectId, CommandId);

/// The runs under way on other computers.
#[derive(Clone, Default)]
pub(super) struct Calls {
    /// One Stop button per command row, for a manual or API run.
    pub(super) visible: Arc<Mutex<HashMap<Key, CancellationToken>>>,
    /// Told when a computer is unpaired. Its rows go with it, and with
    /// them every way to stop what it runs for this computer.
    pub(super) unpaired: Arc<Notify>,
}

/// A command on another computer, and the values for its inputs.
#[derive(Clone, Debug, PartialEq)]
pub struct RemoteAsk {
    pub peer: InstanceId,
    /// An input that takes files has "" here, and its files in `files`.
    pub run: RunOf,
    /// Looked at, for the system that runs the command (`run_files::gather`).
    pub files: Vec<Local>,
}

impl RemoteAsk {
    pub(super) fn key(&self) -> Key {
        (self.peer, self.run.project, self.run.command)
    }
}

impl super::UiState {
    pub(crate) fn remote_command(
        &self,
        (peer, project, cmd): Key,
    ) -> Option<&crate::protocol::RemoteCommand> {
        self.remote_commands
            .get(&peer)?
            .iter()
            .find(|c| (c.project, c.id) == (project, cmd))
    }
}

impl Core {
    /// Runs it there and tells `tell` how the run goes, what it prints
    /// included. Dropping this hangs up, which stops the command on the
    /// other computer.
    pub(super) async fn call_remote(
        &self,
        ask: &RemoteAsk,
        tell: impl FnMut(RunEvent),
    ) -> anyhow::Result<RunEnd> {
        let conn = self.reach_for_run(ask.peer).await?;
        if let Some(cmd) = self.known_offers().into_iter().find(|o| {
            o.computer == ask.peer
                && o.command.project == ask.run.project
                && o.command.id == ask.run.command
                && matches!(
                    o.command.builtin.as_deref(),
                    Some(
                        crate::remote_commands::TRANSFER_STATUS
                            | crate::remote_commands::COMPARE_PROJECT
                    )
                )
        }) {
            let mut tell = tell;
            tell(RunEvent::Asked);
            anyhow::ensure!(
                ask.run.inputs.is_empty() && ask.files.is_empty(),
                "Project checks take no inputs."
            );
            let begins = || tell(RunEvent::Started);
            let report = self.check_status(conn, &cmd, false, begins).await?;
            for line in report.lines(&cmd.computer_name, None) {
                tell(RunEvent::Printed(line));
            }
            return Ok(RunEnd {
                code: Some(0),
                took: None,
            });
        }
        self.follow_remote(conn, ask, tell).await
    }

    /// Connects to a computer that is to run a command, and hears what it
    /// runs for this one now.
    pub(super) async fn reach_for_run(&self, peer: InstanceId) -> anyhow::Result<Connection> {
        let name = self.peer_name(peer);
        // By an address alone, whoever asked couldn't tell which one is off.
        let reached = self.connect(peer).await;
        let mut conn = reached.with_context(|| format!("{name} can't be reached"))?;
        // A version without remote commands can't read the request, and
        // would hang up without a word.
        let offered = match conn.request(&Request::Status).await? {
            Response::Status {
                remote_commands, ..
            } => remote_commands,
            Response::Refused { reason } => bail!("{reason}"),
            _ => None,
        };
        let Some(offered) = offered else {
            bail!(
                "{name} runs a version of Project Transfer without remote commands. Update \
                 it, then try again."
            );
        };
        self.offers(peer, Some(offered));
        Ok(conn)
    }

    /// The run itself, over a connection `reach_for_run` made.
    pub(super) async fn follow_remote(
        &self,
        mut conn: Connection,
        ask: &RemoteAsk,
        tell: impl FnMut(RunEvent),
    ) -> anyhow::Result<RunEnd> {
        let name = self.peer_name(ask.peer);
        let run = conn.follow_run(&ask.run, &ask.files, tell);
        tokio::select! {
            ended = run => ended,
            // Leaving the call hangs up, which stops the command there.
            _ = self.unpaired(ask.peer) => bail!(
                "{name} is no longer paired with this computer, which stopped the run. Pair \
                 with it again to run its commands."
            ),
        }
    }

    /// Ends once `peer` is no longer paired.
    async fn unpaired(&self, peer: InstanceId) {
        loop {
            // Listening before looking, so an unpairing in between isn't
            // missed.
            let told = self.remote_calls.unpaired.notified();
            tokio::pin!(told);
            told.as_mut().enable();
            if !self.shared.peers.read().await.iter().any(|p| p.id == peer) {
                return;
            }
            told.await;
        }
    }

    /// What this computer's user calls the command, with its project, for
    /// sentences about it, and whether each run of it needs approval there,
    /// by what that computer last said.
    fn known_there(&self, key: Key) -> (String, bool) {
        let s = self.ui.lock();
        match s.remote_command(key) {
            // Another project there can have a command of the same name.
            Some(c) => (format!("`{}` in `{}`", c.label, c.project_name), c.gated),
            None => ("a command".into(), false),
        }
    }

    /// Starts the run the user asked for and shows it as it goes.
    pub(super) fn run_remote(&self, ask: RemoteAsk) -> anyhow::Result<()> {
        let key = ask.key();
        let stop = CancellationToken::new();
        {
            let mut calls = lock(&self.remote_calls.visible);
            if calls.contains_key(&key) {
                bail!("That command is already running. Stop it first to run it again.");
            }
            calls.insert(key, stop.clone());
        }
        let name = self.peer_name(ask.peer);
        let (label, gated) = self.known_there(key);
        let shown = CommandRun {
            gated,
            ..CommandRun::asked()
        };
        let clock = shown.clock.clone();
        self.ui.update(|s| {
            s.remote_runs.insert(key, shown);
        });
        let by = self.started_here(key, &name);
        let mut files = Files::asked(&ask);
        let record = super::PastRun::remote(&ask, by)
            .with_files(files.listed.clone())
            .track(&self.ui, &clock);
        self.ui.info(match gated {
            true => format!("Asked {name} to run {label}. Someone there has to approve it first."),
            false => format!("Running {label} on {name}."),
        });
        let core = self.clone();
        tokio::spawn(async move {
            let ui = core.ui.clone();
            files.keep(&ui).await;
            let shown = |event| {
                record.told(&event);
                // That computer has just said anew what it runs, and how.
                let gated = matches!(event, RunEvent::Asked).then(|| core.known_there(key).1);
                ui.update(|s| {
                    if let Some(r) = s.remote_runs.get_mut(&key) {
                        r.gated = gated.unwrap_or(r.gated);
                        r.told(event);
                    }
                })
            };
            let outcome = tokio::select! {
                r = core.call_remote(&ask, shown) => r,
                // Leaving the call hangs up, which stops the command there.
                _ = stop.cancelled() => Ok(RunEnd::default()),
            };
            let took = clock.end(outcome.as_ref().ok().and_then(|end| end.took));
            let [within, after] = timed(took);
            // Nothing went wrong then, on either computer.
            let unapproved = matches!(&outcome, Err(e) if e.is::<NotApproved>());
            let too_soon = outcome
                .as_ref()
                .err()
                .and_then(|e| e.downcast_ref::<TooSoon>());
            let too_soon = too_soon.map(|soon| soon.said(&label, &name));
            let status = match outcome {
                Ok(end) => RunStatus::Exited(end.code),
                Err(e) => RunStatus::Failed(why_not(&e, &name)),
            };
            record.ended(&status);
            match &status {
                RunStatus::Exited(Some(code)) => core.ui.info(format!(
                    "{label} on {name} finished with exit code {code}{within}."
                )),
                RunStatus::Exited(None) => core
                    .ui
                    .info(format!("{label} on {name} was stopped{after}.")),
                // It never started, and nothing went wrong either.
                RunStatus::Failed(_) if too_soon.is_some() => {
                    core.ui.warn(too_soon.unwrap_or_default());
                }
                RunStatus::Failed(e) if unapproved => {
                    core.ui.warn(format!("{label} did not run. {e}"));
                }
                RunStatus::Failed(e) => core.ui.error(match took {
                    Some(_) => format!("{label} on {name} failed{after}: {e}"),
                    None => format!("{label} did not finish on {name}: {e}"),
                }),
                RunStatus::Running => {}
            }
            core.ui.update(|s| {
                if let Some(r) = s.remote_runs.get_mut(&key) {
                    r.status = status;
                    r.waiting = false;
                }
            });
            lock(&core.remote_calls.visible).remove(&key);
        });
        Ok(())
    }

    pub(super) fn stop_remote(&self, key: Key) {
        if let Some(stop) = lock(&self.remote_calls.visible).get(&key) {
            stop.cancel();
        }
    }
}
