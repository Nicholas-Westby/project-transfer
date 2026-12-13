//! Whether a proposal can be shown to this computer's user, item by item,
//! and each item as it would be kept: its types this computer's own. The
//! computer that proposes it checks what it can first, to say so sooner;
//! only these checks decide.

use super::parts::{Wanted, change, changes, file_offer, new, ran_for};
use super::text::{self, tidy_line};
use super::wire::{ItemProblem, Proposed, ProposedItem};
use super::{Item, MAX_ITEMS, State, What};
use crate::input_types::CustomType;
use crate::model::{InstanceId, Project};

/// What a proposal is checked against on the computer it goes to.
pub struct Here<'a> {
    pub projects: &'a [Project],
    /// The types of input this computer's user made.
    pub custom: &'a [CustomType],
    /// The computer that proposes it.
    pub from: InstanceId,
    /// This computer's name, for what the program reads.
    pub me: &'a str,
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
    let change = matches!(item.what, Proposed::Change { .. } | Proposed::Delete { .. });
    if let Some(why) = text::note(&item.note, change) {
        return Some(why);
    }
    let (Proposed::New { inputs, .. } | Proposed::Change { inputs, .. }) = &item.what else {
        return None;
    };
    if let Some(why) = text::inputs(inputs) {
        return Some(why);
    }
    match &item.what {
        Proposed::New {
            label,
            line,
            description,
            ..
        } => text::label(label)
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
            if nothing && inputs.is_empty() {
                return Some(
                    "It changes nothing. Give the command's new \"name\", \"command\", \
                     \"description\" or \"inputs\"."
                        .into(),
                );
            }
            let label = label.as_deref().and_then(text::label);
            let line = line.as_deref().and_then(|l| text::line(&tidy_line(l)));
            label
                .or(line)
                .or_else(|| description.as_deref().and_then(text::description))
        }
        Proposed::PullFiles | Proposed::PushFiles | Proposed::Delete { .. } => None,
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
    let me = here.me;
    let Some(p) = here.projects.iter().find(|p| p.id == item.project) else {
        return Err(format!(
            "{me} has no such project any more. Ask for the list again and propose it for one \
             that is there."
        ));
    };
    let what = match &item.what {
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
            let c = ran_for(p, *command, here)?;
            if earlier.iter().any(|e| changes(e) == Some(c.id)) {
                return Err(
                    "Another item of the proposal changes that command already. Put \
                            both changes in one item."
                        .into(),
                );
            }
            let wanted = Wanted {
                label: label.as_deref(),
                line: line.as_deref(),
                description: description.as_deref(),
                inputs,
            };
            What::Change(change(p, c, &wanted, here, earlier)?)
        }
        Proposed::Delete { command } => {
            let Some(c) = p
                .commands
                .iter()
                .find(|c| c.id == *command && crate::remote_commands::allowed(c, here.from))
            else {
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
        Proposed::PushFiles => file_offer(p, me, earlier, true)?,
        Proposed::PullFiles => file_offer(p, me, earlier, false)?,
    };
    Ok(Item {
        project: p.id,
        note: item.note.trim().to_string(),
        what,
        state: State::Waiting,
        problem: None,
    })
}

#[cfg(test)]
#[path = "check_names_tests.rs"]
mod names_tests;
#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
