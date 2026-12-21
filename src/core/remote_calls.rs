//! Asking a paired computer to run a command it keeps for this one, and
//! reading what the command prints. The other computer decides whether it
//! runs; this side only names the command and gives values for its inputs.

use super::state::{CommandRun, RunStatus};
use super::{Core, lock};
use crate::model::{CommandId, InstanceId};
use crate::net::{Connection, RunEvent};
use crate::protocol::{Request, Response, RunOf};
use crate::run_files::Local;
use anyhow::bail;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

/// A run by the computer that does it and the command.
pub(super) type Key = (InstanceId, CommandId);

/// The runs under way on other computers.
#[derive(Clone, Default)]
pub(super) struct Calls {
    /// One Stop button per command row, for a manual or API run.
    visible: Arc<Mutex<HashMap<Key, CancellationToken>>>,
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

impl Core {
    /// Runs it there and tells `tell` how the run goes, what it prints
    /// included. The exit code at the end is None when something stopped
    /// the command. Dropping this hangs up, which stops the command on the
    /// other computer.
    pub(super) async fn call_remote(
        &self,
        ask: &RemoteAsk,
        tell: impl FnMut(RunEvent),
    ) -> anyhow::Result<Option<i32>> {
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
            let report = self.check_status(conn, &cmd, false).await?;
            tell(RunEvent::Started);
            for line in report.lines() {
                tell(RunEvent::Printed(line));
            }
            return Ok(Some(0));
        }
        self.follow_remote(conn, ask, tell).await
    }

    /// Connects to a computer that is to run a command, and hears what it
    /// runs for this one now.
    pub(super) async fn reach_for_run(&self, peer: InstanceId) -> anyhow::Result<Connection> {
        let name = self.peer_name(peer);
        let mut conn = self.connect(peer).await?;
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
    ) -> anyhow::Result<Option<i32>> {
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

    /// What this computer's user calls the command, for sentences about it.
    fn remote_label(&self, peer: InstanceId, cmd: CommandId) -> String {
        let s = self.ui.lock();
        let known = s.remote_commands.get(&peer);
        let c = known.and_then(|all| all.iter().find(|c| c.id == cmd));
        c.map_or_else(|| "a command".into(), |c| format!("`{}`", c.label))
    }

    /// Starts the run the user asked for and shows it as it goes.
    pub(super) fn run_remote(&self, ask: RemoteAsk) -> anyhow::Result<()> {
        let key = (ask.peer, ask.run.command);
        let stop = CancellationToken::new();
        {
            let mut calls = lock(&self.remote_calls.visible);
            if calls.contains_key(&key) {
                bail!("That command is already running. Stop it first to run it again.");
            }
            calls.insert(key, stop.clone());
        }
        let (name, label) = (
            self.peer_name(ask.peer),
            self.remote_label(ask.peer, ask.run.command),
        );
        self.ui.update(|s| {
            s.remote_runs.insert(key, CommandRun::asked());
        });
        let record = super::PastRun::remote(&ask, format!("You · On {name}")).track(&self.ui);
        self.ui.info(format!("Running {label} on {name}."));
        let core = self.clone();
        tokio::spawn(async move {
            let ui = core.ui.clone();
            let shown = |event| {
                ui.update(|s| {
                    if let Some(r) = s.remote_runs.get_mut(&key) {
                        r.told(event);
                    }
                })
            };
            let outcome = tokio::select! {
                r = core.call_remote(&ask, shown) => r,
                // Leaving the call hangs up, which stops the command there.
                _ = stop.cancelled() => Ok(None),
            };
            let status = match outcome {
                Ok(code) => RunStatus::Exited(code),
                Err(e) => RunStatus::Failed(format!("{e:#}")),
            };
            record.finish((&status).into());
            match &status {
                RunStatus::Exited(Some(code)) => core
                    .ui
                    .info(format!("{label} on {name} finished with exit code {code}.")),
                RunStatus::Exited(None) => core.ui.info(format!("{label} on {name} was stopped.")),
                RunStatus::Failed(e) => core
                    .ui
                    .error(format!("{label} did not finish on {name}: {e}")),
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

    pub(super) fn stop_remote(&self, peer: InstanceId, cmd: CommandId) {
        if let Some(stop) = lock(&self.remote_calls.visible).get(&(peer, cmd)) {
            stop.cancel();
        }
    }
}

/// A program may queue several runs of a command. Only take its row once
/// the host actually starts this run. Never replace a manual run's Stop.
struct ProgramPanel<'a> {
    core: &'a Core,
    key: Key,
    status: RunStatus,
}

impl<'a> ProgramPanel<'a> {
    fn start(core: &'a Core, key: Key, stop: CancellationToken) -> Option<Self> {
        {
            let mut visible = lock(&core.remote_calls.visible);
            let std::collections::hash_map::Entry::Vacant(place) = visible.entry(key) else {
                return None;
            };
            place.insert(stop);
        }
        core.ui.update(|s| {
            if s.peer(key.0).is_some() {
                s.remote_runs.insert(key, CommandRun::started(None));
            }
        });
        Some(Self {
            core,
            key,
            status: RunStatus::Exited(None),
        })
    }

    fn event(&self, event: RunEvent) {
        self.core.ui.update(|s| {
            if let Some(run) = s.remote_runs.get_mut(&self.key) {
                run.told(event);
            }
        });
    }
}

// A timeout or a program going away drops the future along with the
// connection. Make sure its row never remains stuck on Running.
impl Drop for ProgramPanel<'_> {
    fn drop(&mut self) {
        self.core.ui.update(|s| {
            if let Some(run) = s.remote_runs.get_mut(&self.key) {
                run.status = self.status.clone();
            }
        });
        lock(&self.core.remote_calls.visible).remove(&self.key);
    }
}

impl Core {
    pub(super) async fn follow_program(
        &self,
        conn: Connection,
        ask: &RemoteAsk,
        mut tell: impl FnMut(RunEvent),
    ) -> anyhow::Result<Option<i32>> {
        let stop = CancellationToken::new();
        let mut panel = None;
        let report = |event: RunEvent| {
            // Once: said again, it would find this run's own place taken,
            // and dropping the panel would end its row and its Stop.
            if event == RunEvent::Started && panel.is_none() {
                panel = ProgramPanel::start(self, (ask.peer, ask.run.command), stop.clone());
            } else if let Some(p) = &panel {
                p.event(event.clone());
            }
            tell(event);
        };
        let result = tokio::select! {
            result = self.follow_remote(conn, ask, report) => result,
            _ = stop.cancelled() => Ok(None),
        };
        if let Some(mut p) = panel {
            p.status = match &result {
                Ok(code) => RunStatus::Exited(*code),
                Err(e) => RunStatus::Failed(format!("{e:#}")),
            };
        }
        result
    }
}
