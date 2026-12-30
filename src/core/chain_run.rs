//! Running a chain on this computer, for its user, who looked it over, or
//! for a paired computer (`remote_chain`). A chain has a place of its own
//! among the runs for as long as it goes on, which Stop ends, and each of
//! its commands has one only while it runs (`chain_steps`).

use super::chain_steps::{Halt, Steps};
use super::history_files::{Files, PastFile, Seen};
use super::run_clock::timed;
use super::runs::Reservation;
use super::state::{CommandRun, RunStatus};
use super::{Core, RunClock};
use crate::chain::{Args, Chain, InChain, Ready};
use crate::commands::CommandOutput;
use crate::model::{CommandId, InstanceId, Project, ProjectId};
use crate::run_files::RunFolder;
use anyhow::{Context, bail};
use std::time::Duration;
use tokio::sync::mpsc;
use uuid::Uuid;

/// A chain as whoever asked for this run of it saw it.
pub(super) struct ChainRun {
    pub(super) project: Project,
    pub(super) id: CommandId,
    pub(super) steps: Chain<Ready>,
    /// For each of its commands, in the order they stand.
    pub(super) args: Vec<Args>,
    /// The paired computer it is for, when it isn't for this one's user.
    pub(super) asker: Option<Asking>,
    /// Counts the chain's own time, which every part of it can hold.
    pub(super) clock: RunClock,
    /// Its place in the history, which keeps what every part of it prints.
    pub(super) entry: Uuid,
    /// What the history has of the files in `args`, once it runs.
    pub(super) files: Vec<PastFile>,
}

impl ChainRun {
    pub(super) fn source(&self) -> String {
        self.asker
            .as_ref()
            .map_or_else(|| "You".into(), |a| format!("Requested by {}", a.name))
    }

    /// For the record of a step whose command is of `project`.
    pub(super) fn step_source(&self, project: ProjectId) -> String {
        format!("{} · In chain {}", self.source(), self.named_from(project))
    }

    /// What the chain is called where a run of a command of `project` is
    /// shown: "“Release”", or "“Release” in “garden-planner”".
    pub(super) fn named_from(&self, project: ProjectId) -> String {
        let chain = self.project.commands.iter().find(|c| c.id == self.id);
        let chain = chain.map(|chain| InChain {
            project: &self.project,
            chain,
        });
        chain.map_or_else(String::new, |c| c.named(project, |n| format!("“{n}”")))
    }
}

pub(super) struct Asking {
    /// A one-use decision for this entire run, including retries.
    pub(super) approved: bool,
    pub(super) name: String,
    pub(super) id: InstanceId,
    /// Takes everything the run prints.
    pub(super) out: mpsc::Sender<CommandOutput>,
    /// The files that came with the run, which go when it does. Each time
    /// a command runs, it gets copies of its own.
    pub(super) _files: Option<RunFolder>,
    /// What this computer's user saw of them before they approved the run,
    /// until it starts.
    pub(super) seen: Seen,
}

impl Core {
    /// `hash` is of the chain as its user looked it over, and `args` what
    /// they gave for each of its commands.
    pub(super) async fn run_chain(
        &self,
        project: ProjectId,
        id: CommandId,
        hash: String,
        args: Vec<Args>,
    ) -> anyhow::Result<()> {
        let _starting = self.shared.starts.gate.lock().await;
        if self.runs.running(id) {
            bail!("This chain is running. Stop it first.");
        }
        let shown = CommandRun::started(None);
        let (label, run) = {
            let all = self.shared.projects.read().await;
            let p = all
                .iter()
                .find(|p| p.id == project)
                .context("This project was removed.")?;
            let c = p
                .commands
                .iter()
                .find(|c| c.id == id && !c.deleted)
                .context("The chain was removed.")?;
            let chain = c
                .chain
                .as_ref()
                .context("This command is no longer a chain.")?;
            if chain.review(&all, p).map_err(anyhow::Error::msg)? != hash
                || chain.len_steps() != args.len()
            {
                bail!("The chain changed. Look over its steps and run it again.");
            }
            self.shared
                .starts
                .check(p.id, c)
                .map_err(anyhow::Error::msg)?;
            let run = ChainRun {
                project: p.clone(),
                id,
                steps: chain.filled(&all, p).map_err(anyhow::Error::msg)?,
                args,
                asker: None,
                clock: shown.clock.clone(),
                entry: Uuid::new_v4(),
                files: Vec::new(),
            };
            (c.label.clone(), run)
        };
        let held = self.runs.reserve(id, None);
        self.ui.update(|s| {
            s.command_runs.insert(id, shown);
        });
        self.ui.info(format!("Started chain `{label}`."));
        let ui = self.ui.clone();
        self.run_steps(run, held, move |status, took| {
            let [within, after] = timed(took);
            ui.info(match status {
                RunStatus::Exited(Some(0)) => format!("Chain `{label}` passed{within}."),
                RunStatus::Exited(None) => format!("Chain `{label}` was stopped{after}."),
                RunStatus::Failed(why) => format!("Chain `{label}` failed{after}: {why}"),
                _ => format!("Chain `{label}` failed{after}: a step didn't pass."),
            });
        });
        Ok(())
    }

    /// Runs the chain in a task of its own, which keeps its place among
    /// the runs, and shows how it goes. `ended` hears how it went and how
    /// long it took.
    pub(super) fn run_steps(
        &self,
        mut run: ChainRun,
        held: Reservation,
        ended: impl FnOnce(&RunStatus, Option<Duration>) + Send + 'static,
    ) {
        self.shared
            .starts
            .record(run.project.id, run.id, std::time::Instant::now());
        run.clock.start();
        let mut files = Files::of_chain(&mut run);
        run.files.clone_from(&files.listed);
        let record = super::PastRun::chain(&run).track(&self.ui, &run.clock);
        let core = self.clone();
        tokio::spawn(async move {
            files.keep(&core.ui).await;
            let chain = run
                .project
                .commands
                .iter()
                .find(|c| c.id == run.id)
                .expect("reviewed chain");
            let finished = core.shared.run_events.started(run.project.id, chain);
            let steps = Steps::new(&core, &run, &held.stop);
            let went = steps.run().await;
            let took = run.clock.end(None);
            let status = match went {
                _ if held.stop.is_cancelled() => RunStatus::Exited(None),
                Ok(None) => RunStatus::Exited(Some(0)),
                Ok(Some(failed)) => failed,
                Err(Halt::Stopped) => RunStatus::Exited(None),
                Err(Halt::Broken(why)) => {
                    // Its own window says why where it says how the run
                    // went; who asked from elsewhere reads it here.
                    let why = format!("{why:#}");
                    record.print(true, why.as_str());
                    steps.tell_asker(why.clone(), true).await;
                    RunStatus::Failed(why)
                }
            };
            // What a step failed for is in its output already.
            record.finish((&status).into());
            core.ui.update(|s| {
                if let Some(r) = s.command_runs.get_mut(&run.id) {
                    r.status = status.clone();
                    (r.sending, r.at) = (None, None);
                }
            });
            finished(&status, took);
            ended(&status, took);
            if let Some(asker) = &run.asker {
                // Why it failed is in what it printed.
                let code = match status {
                    RunStatus::Exited(code) => code,
                    _ => Some(1),
                };
                let took = took.unwrap_or_default();
                let _ = asker.out.send(CommandOutput::Exited { code, took }).await;
            }
        });
    }
}
