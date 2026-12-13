//! What this computer's user decides about a proposal, and what the sheet
//! showed them, which is what accepting saves.

use super::types::current;
use super::{Change, Item, ProposalId, What, after, shown_hash};
use crate::command_text::CommandText;
use crate::input_types::CustomType;
use crate::model::{Command, InstanceId, Project};

/// Accepts or rejects items of a waiting proposal, with the user's reply.
#[derive(Clone, Debug, PartialEq)]
pub struct Decide {
    pub from: InstanceId,
    pub id: ProposalId,
    /// Each item decided, by its place in the proposal.
    pub items: Vec<(usize, Decision)>,
    /// The reply to the program, as typed. It travels tidied, and the
    /// latest one given is the one it gets.
    pub reply: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Decision {
    /// `shown` is `Shown::hash` of what the sheet showed: accepting saves
    /// that, and nothing that changed after it was drawn.
    Accept {
        shown: String,
    },
    Reject,
}

/// What the sheet shows of an item that is a command: the command as it
/// is, for a change, and as accepting it makes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub before: Option<CommandText>,
    pub after: CommandText,
    pub hash: String,
    /// The names of the types this computer's user made that it gives an
    /// input and that are gone from their Settings since it came.
    pub gone: Vec<String>,
}

impl Shown {
    /// Why accepting it can't save what it shows, if it can't.
    pub fn unacceptable(&self) -> Option<String> {
        let names: Vec<String> = self.gone.iter().map(|n| format!("`{n}`")).collect();
        let (types, are) = match names.len() {
            0 => return None,
            1 => (format!("type {}", names[0]), "is"),
            _ => (format!("types {}", crate::core::name_list(&names)), "are"),
        };
        Some(format!(
            "The input {types} {are} gone from Settings on this computer, so this can't be \
             accepted as it was proposed. Reject it."
        ))
    }
}

/// What accepting `item` would save, as `projects` are now and with the
/// types this computer's user made as `custom`, their Settings, has them:
/// None for Pull files, which saves no text, and for a change to a command
/// that is gone.
pub fn shown(item: &Item, projects: &[Project], custom: &[CustomType]) -> Option<Shown> {
    let of = |before: Option<CommandText>, after: CommandText, gone: Vec<String>| Shown {
        hash: shown_hash(&after),
        before,
        after,
        gone,
    };
    match &item.what {
        What::New(n) => {
            let (types, gone) = current(&n.types, custom);
            Some(of(None, CommandText { types, ..n.text() }, gone))
        }
        What::Change(change) => {
            let c = command(projects, item, change.command)?;
            let (types, gone) = current(&change.types, custom);
            let change = Change {
                types,
                ..change.clone()
            };
            let before = c.text();
            let made = after(&before, &change);
            Some(of(Some(before), made, gone))
        }
        What::Delete { command: id, .. } => {
            let c = command(projects, item, *id)?;
            // Bind consent to the exact target and everyone losing access,
            // including a permission change between drawing and clicking.
            let mut s = of(None, c.text(), Vec::new());
            let bytes = serde_json::to_vec(&(
                "delete",
                item.project,
                id,
                &s.hash,
                &c.remote,
                c.updated_at_ms,
            ))
            .ok()?;
            s.hash = blake3::hash(&bytes).to_hex().to_string();
            Some(s)
        }
        What::PushFiles => {
            // Write permission covers the folders shown on this computer.
            // Moving or adding one invalidates a decision still in flight.
            let p = projects.iter().find(|p| p.id == item.project)?;
            let bytes = serde_json::to_vec(&("push_files", p.id, &p.name, &p.folders)).ok()?;
            Some(Shown {
                before: None,
                after: CommandText::new(crate::remote_commands::PUSH_FILES_LABEL, ""),
                hash: blake3::hash(&bytes).to_hex().to_string(),
                gone: Vec::new(),
            })
        }
        What::PullFiles => None,
    }
}

/// The live command `id` of the item's project.
pub fn command<'p>(
    projects: &'p [Project],
    item: &Item,
    id: crate::model::CommandId,
) -> Option<&'p Command> {
    let p = projects.iter().find(|p| p.id == item.project)?;
    p.commands.iter().find(|c| c.id == id && !c.deleted)
}

#[cfg(test)]
#[path = "decide_tests.rs"]
mod tests;
