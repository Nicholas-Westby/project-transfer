//! Chains in a proposal. A step names the command it runs, which the
//! computer the proposal goes to looks up: one its project has, or a new
//! one an earlier item of the same proposal adds. It need not be one that
//! runs for the proposing computer, which is told no more of those than
//! whether a name it gave is there, as it is of any name it gives a new
//! command. This computer's user sees every step with the text it has now.

use super::check::Here;
use super::parts::free_name;
use super::text::{self, tidy_label};
use super::{Item, What};
use crate::chain::{Chain, CommandRef, eligible};
use crate::model::{Command, CommandId, Project};
use crate::plain::names;
use crate::remote_commands;
use serde::{Deserialize, Serialize};

/// What a step of a proposed chain runs, as this computer found it.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Runs {
    /// A command the project has.
    Command(CommandId),
    /// The new command of the item at this place of the proposal, which is
    /// there once that item is accepted.
    Item(usize),
    /// Another project's command, in a chain that the project has. No
    /// proposal can name one: only this computer's user picks those.
    Elsewhere(CommandRef),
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
pub(super) fn words(steps: &Chain<String>) -> Option<String> {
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
    steps: &Chain<String>,
    here: &Here,
    earlier: &[Item],
) -> Result<NewChain, String> {
    let label = tidy_label(label);
    free_name(p, &label, None, here, earlier)?;
    Ok(NewChain {
        label,
        description: description.trim().to_string(),
        steps: found(p, steps, here, earlier)?,
    })
}

/// The new parts a change to a chain gives, as sent.
pub(super) struct Wanted<'a> {
    pub label: Option<&'a str>,
    pub description: Option<&'a str>,
    pub steps: Option<&'a Chain<String>>,
}

pub(super) fn change(
    p: &Project,
    c: &Command,
    wanted: &Wanted,
    here: &Here,
    earlier: &[Item],
) -> Result<ChainChange, String> {
    let steps = wanted.steps.map(|s| found(p, s, here, earlier));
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
    if same_steps && label.is_none() && description.is_none_or(|d| *d == c.description) {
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
    let runs = chain.map(|_, which| {
        Ok::<_, std::convert::Infallible>(match which.project {
            None => Runs::Command(which.id),
            Some(_) => Runs::Elsewhere(*which),
        })
    });
    runs.unwrap_or_else(|never| match never {})
}

/// The chain with each command that `steps` names found.
fn found(
    p: &Project,
    steps: &Chain<String>,
    here: &Here,
    earlier: &[Item],
) -> Result<Chain<Runs>, String> {
    let steps = steps.clone().tidied();
    steps.map(|step, name| one(p, step, name.trim(), here, earlier))
}

fn one(p: &Project, step: &str, name: &str, here: &Here, earlier: &[Item]) -> Result<Runs, String> {
    let of_project = || {
        earlier
            .iter()
            .enumerate()
            .filter(|(_, i)| i.project == p.id)
    };
    let added = of_project().find(|(_, i)| match &i.what {
        What::New(n) => crate::plain::same(name, &n.label),
        _ => false,
    });
    if let Some((at, _)) = added {
        return Ok(Runs::Item(at));
    }
    // By the name it gets, for one that an earlier item renames.
    let renamed = |c: &Command| {
        of_project().any(|(_, i)| match &i.what {
            What::Change(change) if change.command == c.id => change
                .label
                .as_ref()
                .is_some_and(|l| crate::plain::same(name, l)),
            _ => false,
        })
    };
    let live = p.commands.iter().filter(|c| !c.deleted);
    let found: Vec<&Command> = live
        .filter(|c| names(name, &c.label, c.id) || renamed(c))
        .collect();
    let (me, project) = (here.me, &p.name);
    let short: String = name.chars().take(text::MAX_LABEL_CHARS).collect();
    let c = match found[..] {
        [c] => c,
        [] => {
            return Err(format!(
                "`{project}` on {me} has no command named `{short}`, which step {step} names. \
                 {} For a new command, put the item that adds it before the chain.",
                runs_there(p, here)
            ));
        }
        _ => {
            return Err(format!(
                "`{project}` on {me} has more than one command named `{short}`, which step \
                 {step} names. Give the id of one GET /v1/commands lists, or ask {me}'s user \
                 to rename one."
            ));
        }
    };
    if !eligible(c) {
        return Err(format!(
            "Step {step} names `{}`, which is a chain or a built-in command. A chain runs only \
             commands: name the ones it is to run.",
            c.label
        ));
    }
    Ok(Runs::Command(c.id))
}

/// Either item may come first. A chain renamed without new steps keeps
/// its old ones, while a replacement can leave out the deleted command.
pub(super) fn check_deletion(p: &Project, a: &What, b: &What) -> Result<(), String> {
    let (id, label, other) = match (a, b) {
        (What::Delete { command, label }, other) | (other, What::Delete { command, label }) => {
            (*command, label, other)
        }
        _ => return Ok(()),
    };
    if let What::Groups(plan) = other
        && plan.moves(id)
    {
        return Err("A group cannot move a command proposed for deletion.".into());
    }
    let current;
    let steps = match other {
        What::NewChain(n) => &n.steps,
        What::ChangeChain(c) => match &c.steps {
            Some(steps) => steps,
            None => {
                let now = p.commands.iter().find(|x| x.id == c.command);
                let Some(steps) = now.and_then(|x| x.chain.as_ref()) else {
                    return Ok(());
                };
                current = placed_now(steps);
                &current
            }
        },
        _ => return Ok(()),
    };
    let used = steps
        .numbered()
        .into_iter()
        .find(|(_, s)| s.command == Runs::Command(id));
    if let Some((step, _)) = used {
        return Err(format!(
            "Step {step} runs `{label}`, which another item of the proposal deletes. Leave out one \
             of the two."
        ));
    }
    Ok(())
}

/// The commands the proposing computer may know of.
fn runs_there(p: &Project, here: &Here) -> String {
    let each = p.commands.iter().filter(|c| eligible(c));
    let names: Vec<String> = each
        .filter(|c| remote_commands::allowed(here.projects, p, c, here.from))
        .map(|c| format!("`{}`", c.label))
        .collect();
    match names.is_empty() {
        true => "It runs none there for this computer.".into(),
        false => format!("It runs {} there for this computer.", names.join(", ")),
    }
}

#[cfg(test)]
#[path = "chains_tests.rs"]
mod tests;
