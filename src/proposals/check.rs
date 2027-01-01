//! Whether a proposal can be shown to this computer's user, item by item,
//! and each item as it would be kept: its types this computer's own. The
//! computer that proposes it checks what it can first, to say so sooner;
//! only these checks decide.

use super::parts::{Wanted, change, changes, new, offer, ran_for};
use super::text::{self, tidy_line};
use super::wire::{ItemProblem, Proposed, ProposedItem};
use super::{Item, MAX_ITEMS, State, What, chains};
use crate::input_types::CustomType;
use crate::model::{Command, CommandId, InstanceId, Project, ProjectId};

/// What a proposal is checked against on the computer it goes to.
pub struct Here<'a> {
    pub projects: &'a [Project],
    pub orders:
        &'a std::collections::BTreeMap<crate::model::ProjectId, crate::model::groups::CommandOrder>,
    /// The types of input this computer's user made.
    pub custom: &'a [CustomType],
    /// The computer that proposes it, and its name.
    pub from: InstanceId,
    pub who: &'a str,
    /// This computer's name, for what the program reads.
    pub me: &'a str,
    /// The projects here that the computer has too, as it showed
    /// (`proposals::both_have`).
    pub both: &'a [ProjectId],
}

/// Why a proposal of `count` items isn't one, if it isn't.
pub fn count(count: usize) -> Option<String> {
    match count {
        0 => Some("The proposal has no items. Propose at least one.".into()),
        n if n > MAX_ITEMS => Some(format!(
            "The proposal has {n} items, and one holds at most {MAX_ITEMS}. Propose the rest \
             in another once this one is decided."
        )),
        _ => None,
    }
}

/// What is wrong with an item's own words, which the computer that
/// proposes it can tell as well as the one it goes to.
pub fn words(item: &ProposedItem) -> Option<String> {
    let changes = matches!(
        item.what,
        Proposed::Change { .. }
            | Proposed::ChangeChain { .. }
            | Proposed::Delete { .. }
            | Proposed::Groups(_)
            | Proposed::Ignores(_)
    ) || matches!(&item.what, Proposed::Project(edit) if !edit.create);
    // A note is all the reason that a program on an older version can give.
    let odd = text::reason(&item.reason, changes && item.note.trim().is_empty())
        .or_else(|| text::note(&item.note))
        .or_else(|| item.options.problem(&item.what));
    if odd.is_some() {
        return odd;
    }
    let as_it_is = item.options.is_empty();
    let described = |d: &Option<String>| d.as_deref().and_then(text::description);
    match &item.what {
        Proposed::Project(_) if !as_it_is || !item.note.is_empty() => {
            Some("A project takes no command options or note. Give a reason.".into())
        }
        Proposed::Project(edit) => edit.problem(),
        Proposed::Groups(edits) => super::groups::words(edits).err(),
        Proposed::Ignores(edit) => super::ignores::words(edit),
        Proposed::New {
            label,
            line,
            description,
            inputs,
        } => text::inputs(inputs)
            .or_else(|| text::label(label))
            .or_else(|| text::line(&tidy_line(line)))
            .or_else(|| text::description(description)),
        Proposed::Change {
            label,
            line,
            description,
            inputs,
            ..
        } => {
            let nothing = label.is_none() && line.is_none() && description.is_none();
            if nothing && inputs.is_empty() && as_it_is {
                return Some(
                    "It changes nothing. Give the command's new \"name\", \"command\", \
                     \"description\", \"inputs\" or an option."
                        .into(),
                );
            }
            let line = || line.as_deref().and_then(|l| text::line(&tidy_line(l)));
            text::inputs(inputs)
                .or_else(|| label.as_deref().and_then(text::label))
                .or_else(line)
                .or_else(|| described(description))
        }
        Proposed::NewChain {
            label,
            description,
            steps,
        } => text::label(label)
            .or_else(|| text::description(description))
            .or_else(|| chains::words(steps)),
        Proposed::ChangeChain {
            label,
            description,
            steps,
            ..
        } => {
            if label.is_none() && description.is_none() && steps.is_none() && as_it_is {
                return Some(
                    "It changes nothing. Give the chain's new \"name\", \"chain\", \
                     \"description\" or an option."
                        .into(),
                );
            }
            let label = label.as_deref().and_then(text::label);
            label
                .or_else(|| described(description))
                .or_else(|| steps.as_ref().and_then(chains::words))
        }
        Proposed::PullFiles
        | Proposed::PushFiles
        | Proposed::Environment
        | Proposed::Delete { .. } => None,
    }
}

/// The items as this computer would keep them, or what is wrong with each
/// one that is wrong. Nothing is taken in unless every item is fine.
pub fn take_in(items: &[ProposedItem], here: &Here) -> Result<Vec<Item>, Vec<ItemProblem>> {
    let mut kept: Vec<Item> = Vec::new();
    let mut problems = Vec::new();
    for (at, item) in items.iter().enumerate() {
        match one(item, here, &kept) {
            Ok(item) => kept.push(item),
            Err(problem) => problems.push(ItemProblem { item: at, problem }),
        }
    }
    match problems.is_empty() {
        true => Ok(kept),
        false => Err(problems),
    }
}

fn one(item: &ProposedItem, here: &Here, earlier: &[Item]) -> Result<Item, String> {
    if let Some(why) = words(item) {
        return Err(why);
    }
    if let Proposed::Project(edit) = &item.what {
        return super::project::check(edit, item, here, earlier);
    }
    let me = here.me;
    let Some(p) = here.projects.iter().find(|p| p.id == item.project) else {
        return Err(format!(
            "{me} has no such project any more. Ask for the list again and propose it for one \
             that is there."
        ));
    };
    let what = match &item.what {
        Proposed::Project(_) => unreachable!(),
        Proposed::Groups(edits) => What::Groups(super::groups::plan(p, edits, here, earlier)?),
        Proposed::Ignores(edit) => {
            let another = |i: &Item| i.project == p.id && matches!(i.what, What::Ignores(_));
            if earlier.iter().any(another) {
                return Err("Put this project's ignore rules in one item.".into());
            }
            What::Ignores(edit.clone())
        }
        Proposed::New {
            label,
            line,
            description,
            inputs,
        } => What::New(new(p, label, line, description, inputs, here, earlier)?),
        Proposed::Change {
            command,
            label,
            line,
            description,
            inputs,
        } => {
            let c = to_change(p, *command, here, earlier)?;
            if c.chain.is_some() {
                return Err(format!(
                    "`{}` is a chain on {me}, not a command. Give its steps in \"chain\".",
                    c.label
                ));
            }
            let wanted = Wanted {
                label: label.as_deref(),
                line: line.as_deref(),
                description: description.as_deref(),
                inputs,
                stricter: item.options.tightens(c)?,
            };
            What::Change(change(p, c, &wanted, here, earlier)?)
        }
        Proposed::NewChain {
            label,
            description,
            steps,
        } => What::NewChain(chains::new(p, (label, description), steps, here, earlier)?),
        Proposed::ChangeChain {
            command,
            label,
            description,
            steps,
        } => {
            let c = to_change(p, *command, here, earlier)?;
            if c.chain.is_none() {
                return Err(format!(
                    "`{}` is a command on {me}, not a chain. Give its text in \"command\".",
                    c.label
                ));
            }
            let wanted = chains::Wanted {
                label: label.as_deref(),
                description: description.as_deref(),
                steps: steps.as_ref(),
                stricter: item.options.tightens(c)?,
            };
            What::ChangeChain(chains::change(p, c, &wanted, here, earlier)?)
        }
        Proposed::Delete { command } => {
            let theirs =
                |c: &&Command| crate::remote_commands::allowed(here.projects, p, c, here.from);
            let Some(c) = p.commands.iter().filter(theirs).find(|c| c.id == *command) else {
                return Err(format!(
                    "{me} no longer offers that command to this computer. Ask for the list again."
                ));
            };
            if earlier.iter().any(|e| changes(e) == Some(c.id)) {
                return Err(
                    "Another item already changes or deletes this command. Keep only one.".into(),
                );
            }
            What::Delete {
                command: *command,
                label: c.label.clone(),
            }
        }
        Proposed::PushFiles => offer(p, me, earlier, What::PushFiles)?,
        Proposed::PullFiles => offer(p, me, earlier, What::PullFiles)?,
        Proposed::Environment => offer(p, me, earlier, What::Environment)?,
    };
    // In any project: a chain can run commands of others.
    for other in earlier {
        chains::check_deletion(here.projects, (p.id, &what), (other.project, &other.what))?;
    }
    Ok(Item {
        project: p.id,
        note: text::tidy_label(&item.note),
        reason: text::tidy_label(&item.reason),
        what,
        options: item.options.clone(),
        rejection_reason: String::new(),
        state: State::Waiting,
        problem: None,
    })
}

/// The command or the chain an item changes, which no earlier one does.
fn to_change<'p>(
    p: &'p Project,
    id: CommandId,
    here: &Here,
    earlier: &[Item],
) -> Result<&'p Command, String> {
    let c = ran_for(p, id, here)?;
    if earlier.iter().any(|e| changes(e) == Some(c.id)) {
        return Err(
            "Another item of the proposal changes that command already. Put both changes in one \
             item."
                .into(),
        );
    }
    Ok(c)
}

#[cfg(test)]
#[path = "check_names_tests.rs"]
mod names_tests;
#[cfg(test)]
#[path = "check_tests.rs"]
pub(super) mod tests;
