//! One item of a proposal as a program writes it: a command or a chain to
//! add, change or delete, or a project whose files it asks to copy.

use super::chains;
use crate::chain::Chain;
use crate::command_inputs::PREFIX;
use crate::input_types::MAX_TYPED_INPUTS;
use crate::model::{CommandId, ProjectId};
use crate::proposals::{Proposed, ProposedItem, item_words};
use serde::Deserialize;
use serde_json::{Map, Value};
use uuid::Uuid;

#[derive(Debug, PartialEq)]
pub struct ItemBody {
    /// The project on the other computer, by name or id.
    pub project: String,
    pub note: String,
    pub what: WhatBody,
}

#[derive(Debug, PartialEq)]
pub enum WhatBody {
    Groups(Vec<crate::model::groups::Change>),
    New {
        name: String,
        command: String,
        description: String,
        inputs: Vec<(String, String)>,
    },
    NewChain {
        name: String,
        description: String,
        chain: Chain<String>,
    },
    Change {
        /// The command or the chain to change, by name or id. Which of the
        /// two it is shows once it is found.
        change: String,
        name: Option<String>,
        description: Option<String>,
        command: Option<String>,
        inputs: Vec<(String, String)>,
        chain: Option<Chain<String>>,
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
    note: String,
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
}

impl ItemBody {
    pub fn read(item: Value) -> Result<ItemBody, String> {
        let Some(fields) = item.as_object() else {
            return Err("An item is an object, such as {\"project\": ..., \"name\": ...}.".into());
        };
        let more_than = |taken: &str| {
            let known = [taken, "project", "note"];
            fields.keys().any(|k| !known.contains(&k.as_str()))
        };
        if fields.contains_key("groups") && (more_than("groups") || !fields["groups"].is_array()) {
            return Err(
                "A group item takes only project, note and an array of edits in groups.".into(),
            );
        }
        if fields.contains_key("delete") && more_than("delete") {
            return Err("A deletion takes only project, delete and note.".into());
        }
        if fields
            .get("push_files")
            .is_some_and(|push| push != true || more_than("push_files"))
        {
            return Err(
                "To propose Push files, give only project, push_files set to true and an \
                        optional note."
                    .into(),
            );
        }
        let sent: SentItem = serde_json::from_value(item)
            .map_err(|e| format!("It isn't what an item takes: {e}."))?;
        if sent.project.trim().is_empty() {
            return Err("Say which project, by name or id, in \"project\".".into());
        }
        let item = ItemBody {
            project: sent.project.clone(),
            note: sent.note.clone(),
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
            WhatBody::PullFiles => Proposed::PullFiles,
            WhatBody::PushFiles => Proposed::PushFiles,
        };
        ProposedItem {
            project,
            note: self.note.clone(),
            what,
        }
    }
}

fn what(sent: SentItem) -> Result<WhatBody, String> {
    if let Some(edits) = sent.groups {
        return Ok(WhatBody::Groups(edits));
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

/// Each input given a type, by its variable, with the type's name.
fn inputs(given: &Map<String, Value>) -> Result<Vec<(String, String)>, String> {
    if given.len() > MAX_TYPED_INPUTS {
        return Err(format!(
            "It gives types to {} inputs, and a command has at most {MAX_TYPED_INPUTS}.",
            given.len()
        ));
    }
    let mut out = Vec::new();
    for (name, kind) in given {
        let var = match name.starts_with(PREFIX) {
            true => name.clone(),
            false => format!("{PREFIX}{name}"),
        };
        let rest = &var[PREFIX.len()..];
        let fine = |c: char| c.is_ascii_alphanumeric() || c == '_';
        if rest.is_empty() || !rest.chars().all(fine) || var.len() > 100 {
            return Err(format!(
                "\"inputs\" has `{}`, which isn't an input's name: the command names an input \
                 as $INPUT_NAME, with letters, digits and underscores.",
                name.chars().take(100).collect::<String>()
            ));
        }
        let Some(kind) = kind.as_str().filter(|k| !k.trim().is_empty()) else {
            return Err(format!(
                "\"inputs\" gives {var} no type. Give the type's id, such as \"line\", or the \
                 name of a type made on that computer, as a string."
            ));
        };
        if out.iter().any(|(v, _)| *v == var) {
            return Err(format!("\"inputs\" gives {var} a type twice."));
        }
        out.push((var, kind.trim().to_string()));
    }
    Ok(out)
}
