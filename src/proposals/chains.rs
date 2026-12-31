//! Chains in a proposal. A step names the command it runs, which the
//! computer the proposal goes to looks up (`find`): one its project has,
//! one of another project that the proposing computer may know of, or a
//! new one an earlier item of the same proposal adds. It need not be one
//! that runs for that computer. This computer's user sees every step with
//! the text it has now. What the app does itself is with the proposing
//! computer, as no other one is told of.

mod find;

use super::check::Here;
use super::parts::free_name;
use super::text::{self, tidy_label};
use super::{Item, Named, Received, What};
use crate::chain::{BuiltIn, Chain, CommandRef, Does};
use crate::model::{Command, CommandId, Project, ProjectId};
use find::found;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// What a step of a proposed chain runs, as this computer found it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Runs {
    /// A command the chain's own project has.
    Command(CommandId),
    /// The new command of the item at this place of the proposal, which is
    /// there once that item is accepted, in the project that item is for.
    Item(usize),
    /// A command another project has.
    Elsewhere(CommandRef),
    /// None: the app here does it itself.
    BuiltIn(BuiltIn),
}

/// A new chain as it would be saved here.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct NewChain {
    pub label: String,
    #[serde(default)]
    pub description: String,
    pub steps: Chain<Runs>,
}

/// The parts of a chain a change gives anew. What it leaves out stays.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ChainChange {
    pub command: CommandId,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub steps: Option<Chain<Runs>>,
}

/// What is wrong with the steps of a chain whatever the project has, which
/// the computer that proposes it can tell too.
pub(super) fn words(steps: &Chain<Named>) -> Option<String> {
    if let Err(why) = steps.check_shape() {
        return Some(why);
    }
    let names = steps.group_names().into_iter();
    let mut names = names.filter(|(_, name)| !name.is_empty());
    names.find_map(|(number, name)| text::one_line(name, &format!("The name of group {number}")))
}

pub(super) fn new(
    p: &Project,
    (label, description): (&str, &str),
    steps: &Chain<Named>,
    here: &Here,
    earlier: &[Item],
) -> Result<NewChain, String> {
    let label = tidy_label(label);
    free_name(p, &label, None, here, earlier)?;
    Ok(NewChain {
        label,
        description: description.trim().to_string(),
        steps: found((p, None), steps, here, earlier)?,
    })
}

/// The new parts a change to a chain gives, as sent.
pub(super) struct Wanted<'a> {
    pub label: Option<&'a str>,
    pub description: Option<&'a str>,
    pub steps: Option<&'a Chain<Named>>,
    /// Its options change the chain too (`Options::tightens`).
    pub stricter: bool,
}

pub(super) fn change(
    p: &Project,
    c: &Command,
    wanted: &Wanted,
    here: &Here,
    earlier: &[Item],
) -> Result<ChainChange, String> {
    let steps = wanted
        .steps
        .map(|s| found((p, c.chain.as_ref()), s, here, earlier));
    let change = ChainChange {
        command: c.id,
        label: wanted.label.map(tidy_label),
        description: wanted.description.map(|d| d.trim().to_string()),
        steps: steps.transpose()?,
    };
    let now = c.chain.as_ref().map(placed_now);
    let same_steps = change.steps.is_none() || change.steps == now;
    let label = change.label.as_ref().filter(|l| **l != c.label);
    let description = change.description.as_ref();
    let same_words = label.is_none() && description.is_none_or(|d| *d == c.description);
    if same_steps && same_words && !wanted.stricter {
        return Err(format!(
            "It changes nothing: `{}` is like that already.",
            c.label
        ));
    }
    if let Some(label) = label {
        free_name(p, label, Some(c), here, earlier)?;
    }
    Ok(change)
}

/// The steps of a chain the project has, as a proposal has them.
pub(super) fn placed_now(chain: &Chain) -> Chain<Runs> {
    let runs = chain.map(|_, does| {
        Ok::<_, std::convert::Infallible>(match does {
            Does::Command(which) if which.project.is_none() => Runs::Command(which.id),
            Does::Command(which) => Runs::Elsewhere(*which),
            Does::BuiltIn(b) => Runs::BuiltIn(b.clone()),
        })
    });
    runs.unwrap_or_else(|never| match never {})
}

/// Whether of two items, each with the project it is for, one deletes a
/// command that the other needs. Either may come first. A chain renamed
/// without new steps keeps its old ones, while a replacement can leave out
/// the deleted command.
pub(super) fn check_deletion(
    all: &[Project],
    a: (ProjectId, &What),
    b: (ProjectId, &What),
) -> Result<(), String> {
    let (gone, label, own, other) = match (a, b) {
        ((of, What::Delete { command, label }), (own, other))
        | ((own, other), (of, What::Delete { command, label })) => {
            ((of, *command), label, own, other)
        }
        _ => return Ok(()),
    };
    if let What::Groups(plan) = other
        && gone.0 == own
        && plan.moves(gone.1)
    {
        return Err("A group cannot move a command proposed for deletion.".into());
    }
    let Some(steps) = steps_of(all, own, other) else {
        return Ok(());
    };
    let runs = |runs: &Runs| match runs {
        Runs::Command(id) => Some((own, *id)),
        Runs::Elsewhere(which) => Some((which.of(own), which.id)),
        // A new one, which no item can delete yet, or no command.
        Runs::Item(_) | Runs::BuiltIn(_) => None,
    };
    let mut each = steps.numbered().into_iter();
    if let Some((step, _)) = each.find(|(_, s)| runs(&s.command) == Some(gone)) {
        return Err(format!(
            "Step {step} runs `{label}`, which another item of the proposal deletes. Leave out one \
             of the two."
        ));
    }
    Ok(())
}

/// The steps of the chain that `what`, an item for the project `own`, adds
/// or changes, as accepting it leaves them.
fn steps_of<'a>(all: &[Project], own: ProjectId, what: &'a What) -> Option<Cow<'a, Chain<Runs>>> {
    let change = match what {
        What::NewChain(n) => return Some(Cow::Borrowed(&n.steps)),
        What::ChangeChain(change) => change,
        _ => return None,
    };
    if let Some(steps) = &change.steps {
        return Some(Cow::Borrowed(steps));
    }
    let p = all.iter().find(|p| p.id == own)?;
    let c = p.commands.iter().find(|c| c.id == change.command)?;
    Some(Cow::Owned(placed_now(c.chain.as_ref()?)))
}

/// The projects whose files the item of `r` runs commands on once it is
/// accepted: its own, and each one that a chain has a step of.
pub fn projects_run_in(r: &Received, item: &Item, all: &[Project]) -> Vec<ProjectId> {
    let mut projects = vec![item.project];
    let Some(steps) = steps_of(all, item.project, &item.what) else {
        return projects;
    };
    for (_, step) in steps.numbered() {
        let of = match &step.command {
            Runs::Command(_) | Runs::BuiltIn(_) => item.project,
            Runs::Elsewhere(which) => which.of(item.project),
            Runs::Item(at) => r.items.get(*at).map_or(item.project, |i| i.project),
        };
        if !projects.contains(&of) {
            projects.push(of);
        }
    }
    projects
}

#[cfg(test)]
mod elsewhere_tests;
#[cfg(test)]
pub(super) mod testing;
#[cfg(test)]
#[path = "chains_tests.rs"]
mod tests;
