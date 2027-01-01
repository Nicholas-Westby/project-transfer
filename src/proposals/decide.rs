//! What this computer's user decides about a proposal, and what the sheet
//! showed them, which is what accepting saves.

use super::chains::placed_now;
use super::shown_chain::{ShownChain, now as steps_now, shown_chain};
use super::types::current;
use super::{Change, Item, ProposalId, Received, What, after, alike, shown_hash};
use crate::chain::runs_in;
use crate::command_text::CommandText;
use crate::input_types::CustomType;
use crate::model::{Command, CommandId, InstanceId, Project};
use std::path::Path;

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
    /// Ignore rules as the sheet showed them, but for the lines at
    /// `without`, which its user unticked.
    Rules {
        shown: String,
        without: Vec<usize>,
    },
    Project {
        shown: String,
        folder: Option<std::path::PathBuf>,
    },
    Revise(Box<super::Revision>),
    Reject(String),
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
    /// The steps, when it is a chain.
    pub chain: Option<ShownChain>,
}

impl Shown {
    /// Why accepting it can't save what it shows, if it can't.
    pub fn unacceptable(&self) -> Option<String> {
        if let Some(why) = self.chain.as_ref().and_then(|c| c.broken.clone()) {
            return Some(why);
        }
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

/// Why no other command of `p` than `itself` can be called `label`: no two
/// have names that read alike (`alike`), as a program finds one by its
/// name, and a person tells them apart by it.
pub fn taken(p: &Project, label: &str, itself: Option<CommandId>) -> Option<String> {
    let same = |c: &&Command| !c.deleted && Some(c.id) != itself && alike(&c.label, label);
    let c = p.commands.iter().find(same)?;
    let reads = match c.label == label {
        true => String::new(),
        false => format!(", which reads like `{label}`"),
    };
    let name = &p.name;
    Some(format!(
        "`{name}` has a command named `{}` now{reads}.",
        c.label
    ))
}

/// What accepting the item of `r` at `at` would save, as `projects` are
/// now and with the types this computer's user made as `custom`, their
/// Settings, has them. File grants cover every folder shown in the sheet.
pub fn shown(
    r: &Received,
    at: usize,
    projects: &[Project],
    custom: &[CustomType],
) -> Option<Shown> {
    let item = r.items.get(at)?;
    let of = |before: Option<CommandText>, after: CommandText, gone: Vec<String>| Shown {
        hash: shown_hash(&after),
        before,
        after,
        gone,
        chain: None,
    };
    let mut shown = match &item.what {
        What::New(n) => {
            let (types, gone) = current(&n.types, custom);
            let text = CommandText { types, ..n.text() };
            Some(of(None, item.options.onto(text), gone))
        }
        What::Change(change) => {
            let c = command(projects, item, change.command)?;
            let (types, gone) = current(&change.types, custom);
            let change = Change {
                types,
                ..change.clone()
            };
            let before = c.text();
            let made = item.options.onto(after(&before, &change));
            Some(of(Some(before), made, gone))
        }
        What::NewChain(n) => {
            let p = project(projects, item)?;
            let text = CommandText::new(&n.label, "").described(&n.description);
            let text = item.options.onto(text);
            let runs: &[InstanceId] = match item.options.no_direct {
                true => &[],
                false => &[r.from],
            };
            let chain = shown_chain(r, (projects, p), &n.steps, (runs, &[]), custom);
            Some(Shown {
                chain: Some(chain),
                ..of(None, text, Vec::new())
            })
        }
        What::ChangeChain(change) => {
            let p = project(projects, item)?;
            let c = command(projects, item, change.command)?;
            let is = c.chain.as_ref()?;
            let before = c.text();
            let mut text = item.options.onto(before.clone());
            if let Some(label) = &change.label {
                text.label.clone_from(label);
            }
            if let Some(description) = &change.description {
                text.description.clone_from(description);
            }
            let steps = change.steps.clone().unwrap_or_else(|| placed_now(is));
            let computers = c.remote.as_ref().map(|r| r.computers.as_slice());
            let had: Vec<_> = is.numbered().into_iter().map(|(_, s)| &s.command).collect();
            let who = (computers.unwrap_or_default(), &had[..]);
            let mut chain = shown_chain(r, (projects, p), &steps, who, custom);
            chain.before = Some(steps_now(r, (projects, p), is));
            Some(Shown {
                chain: Some(chain),
                ..of(Some(before), text, Vec::new())
            })
        }
        What::Delete { command: id, .. } => {
            let c = command(projects, item, *id)?;
            let mut s = of(None, c.text(), Vec::new());
            let at = (projects, project(projects, item)?);
            s.chain = c
                .chain
                .as_ref()
                .map(|is| shown_chain(r, at, &placed_now(is), (&[], &[]), custom));
            Some(s)
        }
        What::PushFiles | What::PullFiles | What::Environment => {
            let (_, label) = item.what.built_in()?;
            // Permission covers the folders shown on this computer.
            // Moving or adding one invalidates a decision still in flight.
            let p = project(projects, item)?;
            let facts = (label, p.id, &p.name, &p.folders, &item.options);
            let bytes = serde_json::to_vec(&facts).ok()?;
            Some(Shown {
                before: None,
                after: item.options.onto(CommandText::new(label, "")),
                hash: blake3::hash(&bytes).to_hex().to_string(),
                gone: Vec::new(),
                chain: None,
            })
        }
        What::Project(_) | What::Groups(_) | What::Ignores(_) => None,
    }?;
    if let Some(p) = project(projects, item)
        && item.what.built_in().is_none()
    {
        let target = super::parts::changes(item).and_then(|id| command(projects, item, id));
        let deletion = matches!(item.what, What::Delete { .. });
        shown.hash = reviewed((projects, p), target, deletion, &item.options, &shown)?;
    }
    Some(shown)
}

/// The same script can have a different effect in another folder or
/// when another computer can run it through a chain. Recheck the facts
/// shown beside it under the same lock as the edit.
fn reviewed(
    (all, p): (&[Project], &Project),
    target: Option<&Command>,
    deletion: bool,
    options: &super::Options,
    s: &Shown,
) -> Option<String> {
    let bytes = |path: &Path| path.as_os_str().as_encoded_bytes().to_vec();
    let project = (p.id, &p.name, p.primary, runs_in(p).map(bytes));
    let affected = target.map(|c| {
        let related = match deletion {
            true => crate::chain::with_command(all, p.id, c.id),
            false => crate::chain::run_by_others(all, p.id, c.id),
        };
        let chains: Vec<_> = related
            .into_iter()
            .map(|x| (x.project.id, x.chain.id, &x.chain.label, &x.chain.remote))
            .collect();
        (
            c.id,
            c.linked_to,
            &c.remote,
            deletion.then_some(c.updated_at_ms),
            chains,
        )
    });
    let before = s.before.as_ref().map(shown_hash);
    let steps = s.chain.as_ref().map(|c| {
        // A step of another project runs in that one's folder, which the
        // step itself keeps out of what is written.
        let steps = c.after.numbered().into_iter();
        let folders = steps.map(|(_, s)| s.command.folder.as_deref().map(bytes));
        let folders: Vec<_> = folders.collect();
        // One that copies files does so in every folder of the project.
        let copied = c.after.copies().then(|| {
            let places = crate::chain::places(p);
            places.map(|(id, at)| (id, at.map(bytes))).collect()
        });
        let copied: Vec<_> = copied.unwrap_or_default();
        (&c.before, &c.after, &c.lets, &c.limits, folders, copied)
    });
    let parts = (project, affected, deletion, before, &s.hash, steps, options);
    let mut hash = blake3::Hasher::new();
    serde_json::to_writer(&mut hash, &parts).ok()?;
    Some(hash.finalize().to_hex().to_string())
}

fn project<'p>(projects: &'p [Project], item: &Item) -> Option<&'p Project> {
    projects.iter().find(|p| p.id == item.project)
}

/// The live command `id` of the item's project.
pub fn command<'p>(projects: &'p [Project], item: &Item, id: CommandId) -> Option<&'p Command> {
    let p = project(projects, item)?;
    p.commands.iter().find(|c| c.id == id && !c.deleted)
}

/// The same, if it runs here for the computer `from` now.
pub fn offered<'p>(
    projects: &'p [Project],
    item: &Item,
    id: CommandId,
    from: InstanceId,
) -> Option<&'p Command> {
    let p = project(projects, item)?;
    command(projects, item, id).filter(|c| crate::remote_commands::allowed(projects, p, c, from))
}

#[cfg(test)]
#[path = "decide_tests.rs"]
mod tests;
