//! Two computers with a project that both have, and the chains that one of
//! them runs there.

use crate::chain_support::{named, new_chain, untimed};
use crate::core_support::batch::paired;
use crate::core_support::wait_soon as wait;
use crate::listed_sides::shared;
use project_transfer::chain::{BuiltIn, Chain, Task, With};
use project_transfer::core::{Action, AppCore, RunStatus};
use project_transfer::model::{CommandId, ProjectId};
use std::path::PathBuf;
use tempfile::TempDir;

/// `web`, the same on A and B, which let each other do everything.
pub(crate) struct Two {
    pub(crate) a: AppCore,
    pub(crate) b: AppCore,
    pub(crate) web: ProjectId,
    /// Where each of them has it.
    pub(crate) here: PathBuf,
    pub(crate) there: PathBuf,
    pub(crate) da: TempDir,
    pub(crate) _db: TempDir,
}

pub(crate) fn two() -> Two {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let (web, here, there) = shared(da.path(), &a, &b);
    Two {
        a,
        b,
        web,
        here,
        there,
        da,
        _db: db,
    }
}

impl Two {
    /// `task`, with B where it is with a computer.
    pub(crate) fn task(&self, task: Task) -> BuiltIn {
        let id = self.b.state().me.id;
        let peer = self.a.state().peer(id).unwrap().peer.clone();
        BuiltIn {
            task,
            with: task.needs_computer().then(|| With::of(&peer)),
            over: false,
        }
    }

    /// Saves `steps` as a chain of `web` on A.
    pub(crate) fn saved(&self, steps: Chain) -> CommandId {
        saved(&self.a, self.web, steps)
    }

    pub(crate) fn start(&self, id: CommandId) {
        start(&self.a, self.web, id);
    }

    /// How the run of `id` ended, and what it printed, without times.
    pub(crate) fn ended(&self, id: CommandId) -> (RunStatus, Vec<String>) {
        ended(&self.a, id)
    }

    pub(crate) fn ran(&self, steps: Chain) -> (RunStatus, Vec<String>) {
        let id = self.saved(steps);
        self.start(id);
        self.ended(id)
    }

    pub(crate) fn edit(&self, here: Option<&str>, there: Option<&str>) {
        for (folder, text) in [(&self.here, here), (&self.there, there)] {
            if let Some(text) = text {
                std::fs::write(folder.join("one.txt"), text).unwrap();
            }
        }
    }
}

/// Saves `steps` as a chain of `project`.
pub(crate) fn saved(a: &AppCore, project: ProjectId, steps: Chain) -> CommandId {
    let s = a.state();
    let p = s.project(project).unwrap();
    let name = format!("Chain {}", p.commands.len());
    let edit = new_chain(p, &name, steps, &[]);
    drop(s);
    a.act(Action::SaveChain(edit.into()));
    a.settle();
    named(a.state().project(project).unwrap(), &name)
}

pub(crate) fn start(a: &AppCore, project: ProjectId, id: CommandId) {
    let s = a.state();
    let p = s.project(project).unwrap();
    let c = p.commands.iter().find(|c| c.id == id).unwrap();
    let steps = c.chain.as_ref().unwrap();
    let hash = steps.review(&s.projects, p).unwrap();
    let args = vec![Default::default(); steps.numbered().len()];
    drop(s);
    a.act(Action::RunChain(project, id, hash, args));
    a.settle();
}

/// How the run of `id` ended, and what it printed, without times.
pub(crate) fn ended(a: &AppCore, id: CommandId) -> (RunStatus, Vec<String>) {
    wait(a, "the chain to end", |s| {
        let run = s.command_runs.get(&id);
        run.is_some_and(|r| r.status != RunStatus::Running)
    });
    let s = a.state();
    let run = &s.command_runs[&id];
    let lines = run.lines.iter().map(|l| untimed(&l.text)).collect();
    (run.status.clone(), lines)
}

pub(crate) const OK: RunStatus = RunStatus::Exited(Some(0));
pub(crate) const FAILED: RunStatus = RunStatus::Exited(Some(1));

/// The computer's name, as both of them have the same.
pub(crate) fn name(two: &Two) -> String {
    two.b.state().me.name.clone()
}
