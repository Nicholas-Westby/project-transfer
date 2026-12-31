//! What becomes of a chain when something changes in another project whose
//! commands it runs, and what it means for that project that it runs them.

use super::review::hash;
use super::{Chain, CommandRef, Does};
use crate::model::{Command, CommandId, LocalShare, Project, ProjectId, SharedCommand};
use crate::remote_commands;
use std::collections::HashSet;

/// A chain, with the project it is of.
#[derive(Clone, Copy, Debug)]
pub struct InChain<'a> {
    pub project: &'a Project,
    pub chain: &'a Command,
}

impl<'a> InChain<'a> {
    /// The chains with the command `id` of `project` in them.
    pub(super) fn all(all: &'a [Project], project: ProjectId, id: CommandId) -> Vec<InChain<'a>> {
        let runs_it = |(u, chain): &(InChain, &Chain)| {
            let mut commands = chain.commands().into_iter();
            commands.any(|c| (c.of(u.project.id), c.id) == (project, id))
        };
        chains(all).filter(runs_it).map(|(u, _)| u).collect()
    }

    /// Whether both are the same chain.
    pub fn is(&self, other: &InChain) -> bool {
        (self.project.id, self.chain.id) == (other.project.id, other.chain.id)
    }

    /// Its name, after which one that isn't of the project `at` says whose
    /// it is, with each name as `quoted` writes it: "`Release` in
    /// `garden-planner`".
    pub fn named(&self, at: ProjectId, quoted: impl Fn(&str) -> String) -> String {
        let name = quoted(&self.chain.label);
        match self.project.id == at {
            true => name,
            false => format!("{name} in {}", quoted(&self.project.name)),
        }
    }
}

/// Every chain there is on this computer.
fn chains(all: &[Project]) -> impl Iterator<Item = (InChain<'_>, &Chain)> {
    all.iter().flat_map(|project| {
        let live = project.commands.iter().filter(|c| !c.deleted);
        live.filter_map(move |c| Some((InChain { project, chain: c }, c.chain.as_ref()?)))
    })
}

/// The chains of other projects that run commands of `project`.
pub fn using_project(all: &[Project], project: ProjectId) -> Vec<InChain<'_>> {
    let uses = |chain: &Chain| {
        let mut commands = chain.commands().into_iter();
        commands.any(|c| c.project == Some(project))
    };
    let others = chains(all).filter(|(u, _)| u.project.id != project);
    others
        .filter(|(_, chain)| uses(chain))
        .map(|(u, _)| u)
        .collect()
}

/// Whether other computers may run a chain here, be it paused for now or
/// not, that has commands of `project`, another one, run in its folder. It
/// need not have those commands now: a transfer could bring them back.
pub fn others_run_in(all: &[Project], project: ProjectId) -> bool {
    let mut used = using_project(all, project).into_iter();
    used.any(|u| remote_commands::runs_for_others(u.chain))
}

/// Whether other computers may run a chain of `p`, be it paused for now or
/// not, that reads or writes the project's files with a paired computer.
pub fn copied_for_others(p: &Project) -> bool {
    let reads = |c: &Command| {
        let chain = c.chain.iter().flat_map(Chain::built_ins);
        remote_commands::runs_for_others(c) && chain.into_iter().any(|b| b.with.is_some())
    };
    p.commands.iter().any(reads)
}

/// A project took the id `to` in place of `from` (`transfer::link`): the
/// chains that run its commands go on naming them. What their user allowed
/// stays so, and one that waits for its user still does.
pub fn follow_link(all: &mut [Project], from: ProjectId, to: ProjectId) {
    for p in all {
        // Its own chains may name a project that had this id before it.
        let now = (p.id != to).then_some(to);
        let moved = |c: &mut CommandRef| {
            if c.project == Some(from) || (now.is_none() && c.project == Some(to)) {
                c.project = now;
            }
        };
        for c in &mut p.commands {
            let Some(chain) = &mut c.chain else { continue };
            let was = hash(chain);
            chain.each_mut(|does| does.command_mut().into_iter().for_each(&moved));
            let Some(r) = &mut c.remote else { continue };
            if r.allowed_hash == was {
                r.allowed_hash = hash(chain);
            }
            r.texts.iter_mut().for_each(|t| moved(&mut t.command));
        }
    }
}

/// `follow_link` for the chains of this computer's library, where a step
/// without a project is a shared script and none is any project's own.
pub fn library_follows(library: &mut [SharedCommand], from: ProjectId, to: ProjectId) {
    for s in library {
        if let Some(LocalShare::Chain(chain)) = &mut s.local {
            chain.each_mut(|does| {
                if let Does::Command(c) = does
                    && c.project == Some(from)
                {
                    c.project = Some(to);
                }
            });
        }
    }
}

/// Some projects may no longer be on this computer. Their commands' texts
/// are then no longer allowed in any chain: another computer could send a
/// project of that id again, with the same texts, to a folder that it
/// names, and a chain would run there that its user has not looked at
/// since.
pub fn forget_gone(all: &mut [Project]) {
    let here: HashSet<ProjectId> = all.iter().map(|p| p.id).collect();
    let chains = all.iter_mut().flat_map(|p| &mut p.commands);
    for r in chains.filter_map(|c| c.remote.as_mut()) {
        r.texts
            .retain(|t| t.command.project.is_none_or(|p| here.contains(&p)));
    }
}

#[cfg(test)]
#[path = "elsewhere_tests.rs"]
mod tests;
