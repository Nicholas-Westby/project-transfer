//! A proposed chain as its sheet shows it, which is what accepting saves:
//! each step with the text its command has now, or gets from an earlier
//! item of the same proposal, and for each computer that would run the
//! chain, the commands it lets that computer run that it can't run by
//! itself.

use super::chains::{Runs, placed_now};
use super::types::current;
use super::{Item, Received, State, What};
use crate::chain::{Chain, CommandRef, Found, Shown, member, why_gone};
use crate::input_types::CustomType;
use crate::model::{InstanceId, Os, Project};
use crate::remote_commands::allowed;
use serde::Serialize;
use std::num::NonZeroU32;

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
    Waiting(Shown),
    Gone(String),
}

/// What the sheet shows of the chain `steps`, which an item of `r` would
/// have run in `p`, one of the projects `all`, for `computers`. `had` are
/// the commands it runs now, if there is such a chain.
pub(super) fn shown_chain(
    r: &Received,
    (all, p): (&[Project], &Project),
    steps: &Chain<Runs>,
    (computers, had): (&[InstanceId], &[CommandRef]),
    custom: &[CustomType],
) -> ShownChain {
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
            Stands::Waiting(_) | Stands::Gone(_) => None,
        });
        let (shown, runs_for): (Shown, &dyn Fn(InstanceId) -> bool) = match &stands {
            Stands::Command(which, f) => {
                let runs = |id| had.contains(which) || allowed(all, f.project, f.command, id);
                (f.shown(), &{ runs })
            }
            // A new command runs for the computer that proposes it alone.
            Stands::Waiting(shown) => {
                if !first.contains(&shown.label) {
                    first.push(shown.label.clone());
                }
                (shown.clone(), &|id| id == r.from)
            }
            Stands::Gone(why) => {
                broken.get_or_insert_with(|| why.clone());
                (gone(), &|_| true)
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
    r: &Received,
    (all, p): (&'p [Project], &'p Project),
    step: &str,
    runs: &Runs,
    custom: &[CustomType],
) -> Stands<'p> {
    let there = |which: CommandRef| match member(all, p, which) {
        Some(found) => Stands::Command(which, found),
        None => Stands::Gone(format!(
            "{}, so the chain can't be accepted. Reject it.",
            why_gone(all, p, step, which)
        )),
    };
    match runs {
        Runs::Command(id) => there((*id).into()),
        Runs::Elsewhere(which) => there(*which),
        Runs::Item(at) => match r.items.get(*at) {
            Some(Item {
                what: What::New(n),
                state: State::Waiting,
                ..
            }) => Stands::Waiting(Shown {
                label: n.label.clone(),
                line: n.line.clone(),
                description: n.description.clone(),
                input_types: current(&n.types, custom).0,
                created_on: Os::current(),
                project: None,
                folder: None,
            }),
            Some(Item {
                state: State::Accepted { command },
                ..
            }) => there((*command).into()),
            Some(Item {
                what: What::New(n), ..
            }) => Stands::Gone(format!(
                "Step {step} runs `{}`, which you rejected, so the chain can't be accepted. \
                 Reject it too.",
                n.label
            )),
            _ => Stands::Gone("The chain can't be accepted as it is. Reject it.".into()),
        },
    }
}

/// What stands for a command that is gone.
fn gone() -> Shown {
    Shown {
        label: "A command that is gone".into(),
        line: String::new(),
        description: String::new(),
        input_types: Vec::new(),
        created_on: Os::current(),
        project: None,
        folder: None,
    }
}

/// The chain to save once everything it runs is there.
pub fn placed(steps: &Chain<Runs>, items: &[Item]) -> Result<Chain, String> {
    steps.map(|step, runs| match runs {
        Runs::Command(id) => Ok((*id).into()),
        Runs::Elsewhere(which) => Ok(*which),
        Runs::Item(at) => match items.get(*at).map(|i| i.state) {
            Some(State::Accepted { command }) => Ok(command.into()),
            _ => Err(format!(
                "Step {step} runs a command that this proposal adds. Accept that one first."
            )),
        },
    })
}

#[cfg(test)]
#[path = "shown_chain_tests.rs"]
mod tests;
