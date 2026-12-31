//! A step of a chain that the app does itself (`chain::BuiltIn`), as a part
//! of the chain's run: a report on this computer or a backup. A push or a pull
//! is in `chain_copy`, and a look at how the two copies differ in
//! `chain_compare`.
//!
//! What a step prints goes to whoever runs the chain. For another computer
//! "this computer" would be that one, so it reads this one's name, and of
//! what went wrong only what can't name a folder here.

use super::chain_steps::{Halt, Steps, Turn};
use super::launch::for_environment;
use super::peers::NOT_PAIRED;
use super::state::RunStatus;
use super::stopped::Stopped;
use super::{RunClock, lock};
use crate::chain::{BuiltIn, Task};
use crate::commands::{self, CommandOutput};
use crate::control::compare_said::HERE;
use crate::model::{Direction, InstanceId};
use crate::net::{NotAllowed, Place};
use crate::transfer::Stage;
use anyhow::{Context, anyhow};
use std::sync::Mutex;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

/// One such step, one of the times it runs.
pub(super) struct Doing<'a> {
    pub(super) b: &'a BuiltIn,
    pub(super) turn: &'a Turn<'a>,
    /// Counts what the step takes, without its waits.
    pub(super) clock: &'a RunClock,
    /// What this computer is called where this is read.
    pub(super) here: &'a str,
}

/// What went wrong in words that name no folder here, so that another
/// computer that runs the chain can have them.
#[derive(Debug)]
pub(super) struct ForAll(pub(super) String);

impl std::fmt::Display for ForAll {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ForAll {}

/// The paired computer a step is with.
#[derive(Clone)]
pub(super) struct Other {
    pub(super) id: InstanceId,
    pub(super) name: String,
}

impl Steps<'_> {
    pub(super) async fn built_in(
        &self,
        b: &BuiltIn,
        turn: &Turn<'_>,
        clock: &RunClock,
    ) -> Result<RunStatus, Halt> {
        {
            let all = self.core.shared.projects.read().await;
            self.still(&all, turn.step)?;
        }
        let here = match &self.run.asker {
            None => HERE.to_string(),
            Some(_) => self.core.shared.settings.read().await.name.clone(),
        };
        let doing = Doing {
            b,
            turn,
            clock,
            here: &here,
        };
        match b.task {
            Task::PushFiles => self.copied(&doing, Direction::Push).await,
            Task::PullFiles => self.copied(&doing, Direction::Pull).await,
            Task::CompareProject => self.compared(&doing, true).await,
            Task::TransferStatus => self.compared(&doing, false).await,
            Task::Environment => self.environment(&doing).await,
            Task::Backup => self.backed_up(&doing).await,
            Task::Unknown => Err(anyhow!("{}", b.about()).into()),
        }
    }

    /// Why the step can't go on. What went wrong can name a folder here, so
    /// another computer that runs the chain learns only that it did.
    pub(super) fn wrong(&self, doing: &Doing<'_>, e: &anyhow::Error, writing: bool) -> RunStatus {
        if e.is::<ForAll>() {
            return RunStatus::Failed(e.to_string());
        }
        if let Some(not) = e.downcast_ref::<NotAllowed>() {
            return RunStatus::Failed(not.said(doing.here));
        }
        let stopped = Stopped::of(e, writing);
        let with = doing.b.with.as_ref().map_or("", |w| &w.name);
        let why = match with {
            "" => stopped.why.clone(),
            _ => stopped.said(with),
        };
        if self.run.asker.is_none() || stopped.unapproved.is_some() {
            return RunStatus::Failed(why);
        }
        self.show(&why, true);
        if stopped.place == Some(Place::Connection) && !with.is_empty() {
            return RunStatus::Failed(format!("Lost the connection to {with}."));
        }
        let (title, me) = (doing.b.title(), doing.here);
        RunStatus::Failed(format!(
            "`{title}` failed. Why shows only on {me}, as it can name folders there."
        ))
    }

    /// `e`, for why this computer has no connection to the one called
    /// `name`: it can tell of addresses, which stay here.
    pub(super) fn unreached(&self, e: anyhow::Error, name: &str) -> anyhow::Error {
        if self.run.asker.is_none() {
            return e;
        }
        self.show(&format!("{e:#}"), true);
        ForAll(format!("Could not connect to {name}.")).into()
    }

    /// The computer that the step is with, by the name it has now.
    pub(super) async fn other(&self, b: &BuiltIn) -> anyhow::Result<Other> {
        let id = b.with.as_ref().map(|w| w.id);
        let peers = self.core.shared.peers.read().await;
        let peer = peers.iter().find(|p| Some(p.id) == id);
        let peer = peer.context(ForAll(NOT_PAIRED.into()))?;
        Ok(Other {
            id: peer.id,
            name: peer.name.clone(),
        })
    }

    /// Does `work` and says meanwhile what it is `at`. Stop drops it.
    pub(super) async fn watched<T>(
        &self,
        work: impl Future<Output = T>,
        at: &mut UnboundedReceiver<String>,
    ) -> Result<T, Halt> {
        tokio::pin!(work);
        loop {
            tokio::select! {
                biased;
                () = self.stop.cancelled() => return Err(Halt::Stopped),
                done = &mut work => return Ok(done),
                Some(text) = at.recv() => self.now(text).await,
            }
        }
    }

    /// Starts this app's program, as a run of Environment does, and passes
    /// on what it prints.
    async fn environment(&self, doing: &Doing<'_>) -> Result<RunStatus, Halt> {
        let step = doing.turn.step;
        let folder = for_environment(step.folder.clone());
        let (tx, rx) = commands::ahead();
        let running = match self.core.launch(&step.command, &folder, &[], tx, false) {
            Ok(running) => running,
            Err(e) => return Ok(self.wrong(doing, &e, false)),
        };
        doing.clock.start_at(running.started);
        // What it printed is read by a thread, as nothing waits in here.
        let (pass, mut printed) = unbounded_channel();
        std::thread::spawn(move || rx.into_iter().all(|out| pass.send(out).is_ok()));
        let mut stopped = false;
        loop {
            tokio::select! {
                out = printed.recv() => match out {
                    Some(CommandOutput::Line { stderr, text, .. }) => {
                        self.say(text, stderr).await;
                    }
                    Some(CommandOutput::Exited { code, took }) => {
                        doing.clock.end(Some(took));
                        return Ok(RunStatus::Exited(code));
                    }
                    Some(CommandOutput::Failed(why)) => {
                        return Ok(self.wrong(doing, &anyhow!(why), false));
                    }
                    Some(CommandOutput::At { .. } | CommandOutput::Step { .. }) => {}
                    None => return Err(anyhow!("Lost track of how the step ended.").into()),
                },
                () = self.stop.cancelled(), if !stopped => {
                    stopped = true;
                    running.stop();
                }
            }
        }
    }

    async fn backed_up(&self, doing: &Doing<'_>) -> Result<RunStatus, Halt> {
        doing.clock.start();
        let saved = match self.core.back_up_for_chain().await {
            Ok(saved) => saved,
            Err(e) => return Ok(self.wrong(doing, &e, true)),
        };
        // Where the data folder is, is no business of another computer.
        let text = match &self.run.asker {
            None => format!("Saved the backup {}.", saved.display()),
            Some(_) => {
                let name = saved.file_name().unwrap_or_default().to_string_lossy();
                format!("Saved the backup {name} on {}.", doing.here)
            }
        };
        self.say(text, false).await;
        Ok(RunStatus::Exited(Some(0)))
    }
}

/// Holds the chain's time and the step's while the other computer has yet
/// to say yes, and tells what is waited for.
pub(super) struct Waits<'a> {
    held: Mutex<Option<[super::run_clock::Held<'a>; 2]>>,
    clock: &'a RunClock,
    name: &'a str,
    running: &'a str,
    tell: &'a UnboundedSender<String>,
}

impl<'a> Waits<'a> {
    pub(super) fn new(
        steps: &'a Steps<'_>,
        doing: &'a Doing<'_>,
        name: &'a str,
        tell: &'a UnboundedSender<String>,
    ) -> Waits<'a> {
        Waits {
            held: Mutex::new(Some([steps.run.clock.hold(), doing.clock.hold()])),
            clock: doing.clock,
            name,
            running: &doing.turn.running,
            tell,
        }
    }

    pub(super) fn reached(&self, stage: Stage) {
        let at = match stage {
            Stage::Asked => format!("Waiting for approval on {}", self.name),
            Stage::Cleared => {
                drop(lock(&self.held).take());
                self.running.to_string()
            }
        };
        self.clock.reached(stage);
        let _ = self.tell.send(at);
    }
}
