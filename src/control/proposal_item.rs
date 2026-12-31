//! One item of a proposal as a program writes it: a command or a chain to
//! add, change or delete, or a project whose files it asks to copy.

use super::chains;
use super::proposal_inputs::inputs;
use super::proposal_options::{SentOptions, SentRules};
use crate::chain::Chain;
use crate::model::{CommandId, ProjectId};
use crate::proposals::text::NO_REASON;
use crate::proposals::{IgnoreEdit, Named, Options, Proposed, ProposedItem, item_words};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::num::NonZeroU32;
use uuid::Uuid;

#[derive(Debug, PartialEq)]
pub struct ItemBody {
    /// The project on the other computer, by name or id.
    pub project: String,
    /// Why the program proposes it.
    pub reason: String,
    pub what: WhatBody,
    pub options: Options,
}

#[derive(Debug, PartialEq)]
pub enum WhatBody {
    Groups(Vec<crate::model::groups::Change>),
    Ignores(IgnoreEdit),
    New {
        name: String,
        command: String,
        description: String,
        inputs: Vec<(String, String)>,
    },
    NewChain {
        name: String,
        description: String,
        chain: Chain<Named>,
    },
    Change {
        /// The command or the chain to change, by name or id. Which of the
        /// two it is shows once it is found.
        change: String,
        name: Option<String>,
        description: Option<String>,
        command: Option<String>,
        inputs: Vec<(String, String)>,
        chain: Option<Chain<Named>>,
    },
    Delete(String),
    PullFiles,
    PushFiles,
}

/// Unknown fields are refused, so a misspelt one is said, not ignored.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SentItem {
    project: String,
    #[serde(default)]
    reason: Option<String>,
    /// What `reason` was called at first.
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    inputs: Map<String, Value>,
    #[serde(default)]
    chain: Option<Value>,
    #[serde(default)]
    change: Option<String>,
    #[serde(default)]
    delete: Option<String>,
    #[serde(default)]
    pull_files: Option<bool>,
    #[serde(default)]
    push_files: Option<bool>,
    groups: Option<Vec<crate::model::groups::Change>>,
    ignores: Option<SentRules>,
    // Named here one by one: `flatten` would take unknown fields too.
    require_approval: Option<bool>,
    rate_limit_seconds: Option<NonZeroU32>,
    hide_script: Option<bool>,
    run_directly: Option<bool>,
    group: Option<String>,
}

impl ItemBody {
    pub fn read(item: Value) -> Result<ItemBody, String> {
        let Some(fields) = item.as_object() else {
            return Err("An item is an object, such as {\"project\": ..., \"name\": ...}.".into());
        };
        let more_than = |taken: &[&str]| {
            let known = |k: &str| matches!(k, "project" | "reason" | "note") || taken.contains(&k);
            fields.keys().any(|k| !known(k))
        };
        if let Some(edits) = fields.get("groups")
            && (more_than(&["groups"]) || !edits.is_array())
        {
            return Err(
                "A group item takes only project, reason and an array of edits in groups.".into(),
            );
        }
        if fields.contains_key("ignores") && more_than(&["ignores"]) {
            return Err("An item with ignore rules takes only project, reason and ignores.".into());
        }
        if fields.contains_key("delete") && more_than(&["delete"]) {
            return Err("A deletion takes only project, delete and reason.".into());
        }
        if let Some(push) = fields.get("push_files")
            && (push != true || more_than(&["push_files", "require_approval"]))
        {
            return Err(
                "To propose Push files, give only project, push_files set to true and an \
                 optional reason or require_approval."
                    .into(),
            );
        }
        let mut sent: SentItem = serde_json::from_value(item)
            .map_err(|e| format!("It isn't what an item takes: {e}."))?;
        if sent.project.trim().is_empty() {
            return Err("Say which project, by name or id, in \"project\".".into());
        }
        let options = SentOptions {
            require_approval: sent.require_approval,
            rate_limit_seconds: sent.rate_limit_seconds,
            hide_script: sent.hide_script,
            run_directly: sent.run_directly,
            group: sent.group.take(),
        };
        let changes = sent.change.is_some()
            || sent.delete.is_some()
            || sent.groups.is_some()
            || sent.ignores.is_some();
        let item = ItemBody {
            project: sent.project.clone(),
            reason: reason(sent.reason.take(), sent.note.take(), changes)?,
            options: options.read(sent.change.is_some())?,
            what: what(sent)?,
        };
        // The other computer holds it to the same rules; saying so here is
        // sooner, and names the field.
        let of_chain = matches!(&item.what, WhatBody::Change { chain: Some(_), .. });
        match item_words(&item.proposed(Uuid::nil(), (Uuid::nil(), of_chain))) {
            Some(why) => Err(why),
            None => Ok(item),
        }
    }

    /// The item as it travels, with the project and the command it is
    /// about as the core found them on the other computer: the command's
    /// id, and whether it is a chain.
    pub fn proposed(&self, project: ProjectId, of: (CommandId, bool)) -> ProposedItem {
        let (found, of_chain) = of;
        let what = match &self.what {
            WhatBody::New {
                name,
                command,
                description,
                inputs,
            } => Proposed::New {
                label: name.clone(),
                line: command.clone(),
                description: description.clone(),
                inputs: inputs.clone(),
            },
            WhatBody::NewChain {
                name,
                description,
                chain,
            } => Proposed::NewChain {
                label: name.clone(),
                description: description.clone(),
                steps: chain.clone(),
            },
            WhatBody::Change {
                name,
                description,
                chain,
                ..
            } if of_chain => Proposed::ChangeChain {
                command: found,
                label: name.clone(),
                description: description.clone(),
                steps: chain.clone(),
            },
            WhatBody::Change {
                name,
                description,
                command,
                inputs,
                ..
            } => Proposed::Change {
                command: found,
                label: name.clone(),
                line: command.clone(),
                description: description.clone(),
                inputs: inputs.clone(),
            },
            WhatBody::Delete(_) => Proposed::Delete { command: found },
            WhatBody::Groups(edits) => Proposed::Groups(edits.clone()),
            WhatBody::Ignores(edit) => Proposed::Ignores(edit.clone()),
            WhatBody::PullFiles => Proposed::PullFiles,
            WhatBody::PushFiles => Proposed::PushFiles,
        };
        ProposedItem {
            project,
            note: String::new(),
            reason: self.reason.clone(),
            what,
            options: self.options.clone(),
        }
    }
}

/// The reason a program gives. A `note`, as this was called while it could
/// say no more than what changes, still does for something new.
fn reason(reason: Option<String>, note: Option<String>, changes: bool) -> Result<String, String> {
    match (reason, note) {
        (Some(_), Some(_)) => {
            Err("\"reason\" has taken the place of \"note\". Give only \"reason\".".into())
        }
        (None, Some(_)) if changes => Err(NO_REASON.into()),
        (reason, note) => Ok(reason.or(note).unwrap_or_default()),
    }
}

fn what(sent: SentItem) -> Result<WhatBody, String> {
    if let Some(edits) = sent.groups {
        return Ok(WhatBody::Groups(edits));
    }
    if let Some(rules) = sent.ignores {
        return Ok(WhatBody::Ignores(rules.read()));
    }
    let inputs = inputs(&sent.inputs)?;
    if sent.push_files == Some(true) {
        return Ok(WhatBody::PushFiles);
    }
    if let Some(delete) = sent.delete {
        if delete.trim().is_empty() {
            return Err("Give the name or id of the command to delete.".into());
        }
        return Ok(WhatBody::Delete(delete));
    }
    if let Some(pull) = sent.pull_files {
        if sent.change.is_some() {
            return Err(
                "An item either changes a command or asks for Pull files, not both. Propose \
                 them as two items."
                    .into(),
            );
        }
        if !pull {
            return Err("\"pull_files\" is true or left out.".into());
        }
        let given = [&sent.name, &sent.command, &sent.description];
        let given = given.iter().any(|g| g.is_some());
        if given || !inputs.is_empty() || sent.chain.is_some() {
            return Err(
                "Pull files is built in: give it no \"name\", \"command\", \"description\", \
                 \"inputs\" or \"chain\"."
                    .into(),
            );
        }
        return Ok(WhatBody::PullFiles);
    }
    if sent.chain.is_some() && (sent.command.is_some() || !inputs.is_empty()) {
        return Err(
            "A chain runs other commands and has no text or inputs of its own: give either \
             \"chain\", or \"command\" and its \"inputs\"."
                .into(),
        );
    }
    let chain = sent.chain.as_ref().map(chains::read).transpose()?;
    if let Some(change) = sent.change {
        if change.trim().is_empty() {
            return Err("Say which command to change, by name or id, in \"change\".".into());
        }
        return Ok(WhatBody::Change {
            change,
            name: sent.name,
            description: sent.description,
            command: sent.command,
            inputs,
            chain,
        });
    }
    let description = sent.description.unwrap_or_default();
    match (sent.name, sent.command, chain) {
        (Some(name), None, Some(chain)) => Ok(WhatBody::NewChain {
            name,
            description,
            chain,
        }),
        (Some(name), Some(command), None) => Ok(WhatBody::New {
            name,
            command,
            description,
            inputs,
        }),
        _ => Err(
            "A new command needs a \"name\" and a \"command\" to run, and a new chain a \
             \"name\" and its steps in \"chain\". To change one there, say which in \"change\"."
                .into(),
        ),
    }
}
