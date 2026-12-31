//! A proposed chain as its sheet shows it, which is what accepting saves:
//! each step with the text its command has now, or gets from an earlier
//! item of the same proposal, and for each computer that would run the
//! chain, the commands it lets that computer run that it can't run by
//! itself.

use super::chains::{Runs, placed_now};
use super::types::current;
use super::{Item, Options, Received, State, What};
use crate::chain::{BuiltIn, Chain, CommandRef, Does, Found, Shown};
use crate::chain::{gone_title, member, runs_in, why_gone};
use crate::input_types::CustomType;
use crate::model::{CommandId, InstanceId, Os, Project, ProjectId};
use crate::remote_commands::{allowed, allowed_step};
use serde::Serialize;
use std::num::NonZeroU32;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct ShownChain {
    /// Its steps as they are, for a change and a deletion.
    pub before: Option<Chain<Shown>>,
    /// As accepting the item saves them.
    pub after: Chain<Shown>,
    /// How seldom the command of each step of `after` runs, in the order
    /// the steps stand, where its user limits that.
    pub limits: Vec<Option<NonZeroU32>>,
    pub lets: Vec<Lets>,
    /// The names of the new commands that other items, still waiting, add
    /// and that this chain runs: those have to be accepted first.
    pub first: Vec<String>,
    /// Why it can't be accepted any more.
    pub broken: Option<String>,
}

impl ShownChain {
    /// Why it can't be accepted yet.
    pub fn waits(&self) -> Option<String> {
        super::words::waits("This chain runs", &self.first)
    }
}

/// The commands a chain lets a computer run that it can't run by itself.
/// For a change, only those the chain doesn't run for it already.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Lets {
    pub computer: InstanceId,
    /// Their names, in the order they first stand.
    pub names: Vec<String>,
}

/// What a step runs, as things are now.
enum Stands<'p> {
    Command(CommandRef, Found<'p>),
    /// A new command that isn't accepted yet, and all there is to it.
    Waiting(Shown, &'p Options),
    BuiltIn(&'p BuiltIn),
    /// What it was, and why the chain can't be accepted without it.
    Gone(String, String),
}

/// What the sheet shows of the chain `steps`, which an item of `r` would
/// have run in `p`, one of the projects `all`, for `computers`. `had` is
/// what it does now, if there is such a chain.
pub(super) fn shown_chain(
    r: &Received,
    (all, p): (&[Project], &Project),
    steps: &Chain<Runs>,
    (computers, had): (&[InstanceId], &[&Does]),
    custom: &[CustomType],
) -> ShownChain {
    let had = |does: Does| had.contains(&&does);
    let mut lets: Vec<Lets> = computers
        .iter()
        .map(|id| Lets {
            computer: *id,
            names: Vec::new(),
        })
        .collect();
    let (mut first, mut broken) = (Vec::new(), None);
    let mut limits = Vec::new();
    let after = steps.map(|step, runs| {
        let stands = stands(r, (all, p), step, runs, custom);
        limits.push(match &stands {
            Stands::Command(_, found) => found.command.minimum_s,
            Stands::Waiting(_, options) => options.every_s,
            Stands::BuiltIn(_) | Stands::Gone(..) => None,
        });
        let (shown, runs_for): (Shown, &dyn Fn(InstanceId) -> bool) = match &stands {
            Stands::Command(which, f) => {
                let runs = |id| had((*which).into()) || allowed(all, f.project, f.command, id);
                (f.shown(), &{ runs })
            }
            Stands::BuiltIn(b) => {
                let runs = |id| had((*b).clone().into()) || allowed_step(all, p, b, id);
                (b.shown(), &{ runs })
            }
            // A new command runs for the computer that proposes it alone,
            // if by itself at all.
            Stands::Waiting(shown, options) => {
                let title = shown.title();
                if !first.contains(&title) {
                    first.push(title);
                }
                let runs = |id| id == r.from && !options.no_direct;
                (shown.clone(), &{ runs })
            }
            Stands::Gone(what, why) => {
                broken.get_or_insert_with(|| why.clone());
                (gone(what), &|_| true)
            }
        };
        let name = shown.title();
        for l in &mut lets {
            if !runs_for(l.computer) && !l.names.contains(&name) {
                l.names.push(name.clone());
            }
        }
        Ok::<_, std::convert::Infallible>(shown)
    });
    ShownChain {
        before: None,
        after: after.unwrap_or_else(|never| match never {}),
        limits,
        lets,
        first,
        broken,
    }
}

/// The steps of the chain `c` of `p` as they are now.
pub(super) fn now(r: &Received, at: (&[Project], &Project), chain: &Chain) -> Chain<Shown> {
    shown_chain(r, at, &placed_now(chain), (&[], &[]), &[]).after
}

fn stands<'p>(
    r: &'p Received,
    (all, p): (&'p [Project], &'p Project),
    step: &str,
    runs: &'p Runs,
    custom: &[CustomType],
) -> Stands<'p> {
    let gone = |which: CommandRef| {
        let why = why_gone(all, p, step, which);
        let why = format!("{why}, so the chain can't be accepted. Reject it.");
        Stands::Gone(gone_title(all, p, which), why)
    };
    let there = |which: CommandRef| match member(all, p, which) {
        Some(found) => Stands::Command(which, found),
        None => gone(which),
    };
    match runs {
        Runs::Command(id) => there((*id).into()),
        Runs::Elsewhere(which) => there(*which),
        Runs::BuiltIn(b) => Stands::BuiltIn(b),
        Runs::Item(at) => match r.items.get(*at) {
            Some(Item {
                project,
                what: What::New(n),
                state: State::Waiting,
                options,
                ..
            }) => {
                let Some(of) = all.iter().find(|q| q.id == *project) else {
                    return gone(CommandRef::new(*project, CommandId::nil(), p.id));
                };
                let elsewhere = of.id != p.id;
                let folder = runs_in(of).filter(|_| elsewhere);
                let shown = Shown {
                    label: n.label.clone(),
                    line: n.line.clone(),
                    description: n.description.clone(),
                    input_types: current(&n.types, custom).0,
                    created_on: Os::current(),
                    project: elsewhere.then(|| of.name.clone()),
                    folder: folder.map(PathBuf::from),
                    built_in: None,
                };
                Stands::Waiting(shown, options)
            }
            Some(Item {
                project,
                state: State::Accepted { command },
                ..
            }) => there(CommandRef::new(*project, *command, p.id)),
            Some(Item {
                what: What::New(n), ..
            }) => Stands::Gone(
                format!("{} (rejected)", n.label),
                format!(
                    "Step {step} runs `{}`, which you rejected, so the chain can't be accepted. \
                     Reject it too.",
                    n.label
                ),
            ),
            _ => Stands::Gone(
                "Missing command".into(),
                "The chain can't be accepted as it is. Reject it.".into(),
            ),
        },
    }
}

/// What stands for a command that is gone. Only one that is has no script.
fn gone(what: &str) -> Shown {
    Shown {
        label: what.into(),
        line: String::new(),
        description: String::new(),
        input_types: Vec::new(),
        created_on: Os::current(),
        project: None,
        folder: None,
        built_in: None,
    }
}

/// The chain to save in the project `own` once everything it runs is there.
pub fn placed(own: ProjectId, steps: &Chain<Runs>, items: &[Item]) -> Result<Chain, String> {
    steps.map(|step, runs| match runs {
        Runs::Command(id) => Ok((*id).into()),
        Runs::Elsewhere(which) => Ok((*which).into()),
        Runs::BuiltIn(b) => Ok(b.clone().into()),
        Runs::Item(at) => match items.get(*at) {
            Some(Item {
                project,
                state: State::Accepted { command },
                ..
            }) => Ok(CommandRef::new(*project, *command, own).into()),
            _ => Err(format!(
                "Step {step} runs a command that this proposal adds. Accept that one first."
            )),
        },
    })
}

#[cfg(test)]
#[path = "shown_chain_elsewhere_tests.rs"]
mod elsewhere_tests;
#[cfg(test)]
#[path = "shown_chain_tests.rs"]
mod tests;
