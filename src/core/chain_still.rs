//! Whether a chain that runs is still what was looked over, asked before
//! each of its commands starts.

use super::chain_run::{Asking, ChainRun};
use super::chain_steps::Steps;
use crate::chain::{Chain, CommandRef, Ready, member, places, runs_in};
use crate::model::{CommandId, Project};
use crate::remote_commands;
use anyhow::{Context, anyhow, bail};
use std::path::PathBuf;

impl Steps<'_> {
    /// Even an unchanged step may do work that relies on a later one.
    /// Check the entire review before each start, including retries. The
    /// folder is the one that `next` runs in.
    pub(super) fn still(&self, all: &[Project], next: &Ready) -> anyhow::Result<PathBuf> {
        let ChainRun { project, id, .. } = self.run;
        let p = all
            .iter()
            .find(|p| p.id == project.id)
            .context("The project was removed, so the rest of the chain did not run.")?;
        let steps = self.run.steps.numbered();
        let changed = |r: &Ready| !self.unchanged(all, p, r);
        let elsewhere = |r: &&Ready| r.from.is_some() && changed(r);
        if let Some((n, r)) = steps
            .iter()
            .map(|(n, s)| (n, &s.command))
            .find(|(_, r)| elsewhere(r))
        {
            bail!(
                "Step {n}, `{}`, or the folder it runs in changed while the chain ran, so the \
                 rest of the chain did not run. Look it over before you run it again.",
                r.title()
            );
        }
        let theirs = |asker: &Asking| {
            let chain = p.commands.iter().find(|c| c.id == *id);
            let saved = project.commands.iter().find(|c| c.id == *id);
            chain.zip(saved).is_some_and(|(chain, saved)| {
                remote_commands::allowed(all, p, chain, asker.id)
                    && remote_commands::gated(chain) == remote_commands::gated(saved)
            })
        };
        let as_reviewed = chain_of(p, *id)
            .zip(chain_of(project, *id))
            .is_some_and(|(now, then)| now.does_as(then));
        // The chain's own folder is what each step gets as `CHAIN_FOLDER`,
        // also where it runs in another.
        let same = as_reviewed
            && p.primary == project.primary
            && runs_in(p).is_some()
            && runs_in(p) == runs_in(project)
            && !steps.iter().any(|(_, s)| changed(&s.command))
            && self.run.asker.as_ref().is_none_or(theirs);
        next.folder.clone().filter(|_| same).ok_or_else(|| {
            anyhow!(
                "The chain, its folder or one of its commands changed while it ran, so the rest \
                 of it did not run. Look it over before you run it again."
            )
        })
    }

    fn unchanged(&self, all: &[Project], p: &Project, r: &Ready) -> bool {
        let c = &r.command;
        if let Some(b) = &r.built_in {
            // It copies in every folder that the project has a place for.
            let placed = |p| -> Vec<_> { places(p).filter(|(_, at)| at.is_some()).collect() };
            return !b.task.copies() || placed(p) == placed(&self.run.project);
        }
        member(all, p, CommandRef::new(r.project, c.id, p.id)).is_some_and(|found| {
            let now = found.command;
            found.project.primary == r.primary
                && runs_in(found.project) == r.folder.as_deref()
                && (self.run.asker.is_none()
                    || remote_commands::gated(now) == remote_commands::gated(c))
                && now.label == c.label
                && now.local() == c.local()
                && now.minimum_s == c.minimum_s
                && now.line == c.line
                && now.description == c.description
                && now.input_types == c.input_types
                && now.created_on == c.created_on
        })
    }
}

fn chain_of(p: &Project, id: CommandId) -> Option<&Chain> {
    let c = p.commands.iter().find(|c| c.id == id && !c.deleted)?;
    c.chain.as_ref()
}
