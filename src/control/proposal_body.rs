//! A proposal as a program sends it to `POST /v1/proposals`. Which
//! computer, project and command it names are found by the core
//! (`core::control_proposals`), which asks that computer.

use super::http::Reply;
use crate::command_inputs::PREFIX;
use crate::input_types::MAX_TYPED_INPUTS;
use crate::model::{CommandId, ProjectId};
use crate::proposals::{Proposed, ProposedItem, item_words};
use serde::Deserialize;
use serde_json::{Map, Value};
use uuid::Uuid;

#[derive(Debug, PartialEq)]
pub struct ProposalBody {
    /// The paired computer, by name or id: left out where it is the only
    /// one.
    pub computer: Option<String>,
    pub items: Vec<ItemBody>,
}

#[derive(Debug, PartialEq)]
pub struct ItemBody {
    /// The project on the other computer, by name or id.
    pub project: String,
    pub note: String,
    pub what: WhatBody,
}

#[derive(Debug, PartialEq)]
pub enum WhatBody {
    New {
        name: String,
        command: String,
        description: String,
        inputs: Vec<(String, String)>,
    },
    Change {
        /// The command to change, by name or id.
        change: String,
        name: Option<String>,
        command: Option<String>,
        description: Option<String>,
        inputs: Vec<(String, String)>,
    },
    Delete(String),
    PullFiles,
    PushFiles,
}

/// Unknown fields are refused, so a misspelt one is said, not ignored.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sent {
    #[serde(default)]
    computer: Option<String>,
    items: Vec<Value>,
}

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
    change: Option<String>,
    #[serde(default)]
    delete: Option<String>,
    #[serde(default)]
    pull_files: Option<bool>,
    #[serde(default)]
    push_files: Option<bool>,
}

/// Says what is wrong, and where the help shows it right.
pub fn bad(what: impl std::fmt::Display) -> Reply {
    Reply::error(400, format!("{what} GET /v1/help shows a proposal."))
}

impl ProposalBody {
    pub fn read(body: &[u8]) -> Result<ProposalBody, Reply> {
        let value: Value = serde_json::from_slice(body)
            .ok()
            .filter(Value::is_object)
            .ok_or_else(|| bad("The body isn't JSON with the proposal in an object."))?;
        let sent: Sent = serde_json::from_value(value)
            .map_err(|e| bad(format!("The body isn't what a proposal takes: {e}.")))?;
        if let Some(why) = crate::proposals::count(sent.items.len()) {
            return Err(bad(why));
        }
        let mut items = Vec::new();
        for (at, item) in sent.items.into_iter().enumerate() {
            let item = read_item(item).map_err(|why| bad(format!("items[{at}]: {why}")))?;
            items.push(item);
        }
        let computer = sent.computer.filter(|c| !c.trim().is_empty());
        Ok(ProposalBody { computer, items })
    }
}

fn read_item(item: Value) -> Result<ItemBody, String> {
    if !item.is_object() {
        return Err("An item is an object, such as {\"project\": ..., \"name\": ...}.".into());
    }
    if item.get("delete").is_some()
        && item.as_object().is_some_and(|m| {
            m.keys()
                .any(|k| !matches!(k.as_str(), "delete" | "project" | "note"))
        })
    {
        return Err("A deletion takes only project, delete and note.".into());
    }
    if let Some(push) = item.get("push_files")
        && (push != true
            || item.as_object().is_some_and(|m| {
                m.keys()
                    .any(|k| !matches!(k.as_str(), "push_files" | "project" | "note"))
            }))
    {
        return Err("To propose Push files, give only project, push_files set to true and an optional note.".into());
    }
    let sent: SentItem =
        serde_json::from_value(item).map_err(|e| format!("It isn't what an item takes: {e}."))?;
    if sent.project.trim().is_empty() {
        return Err("Say which project, by name or id, in \"project\".".into());
    }
    let inputs = inputs(&sent.inputs)?;
    let what = if sent.push_files == Some(true) {
        WhatBody::PushFiles
    } else if let Some(delete) = sent.delete {
        if delete.trim().is_empty() {
            return Err("Give the name or id of the command to delete.".into());
        }
        WhatBody::Delete(delete)
    } else {
        match (sent.change, sent.pull_files) {
            (Some(_), Some(_)) => {
                return Err(
                    "An item either changes a command or asks for Pull files, not both. \
                        Propose them as two items."
                        .into(),
                );
            }
            (None, Some(false)) => {
                return Err("\"pull_files\" is true or left out.".into());
            }
            (None, Some(true)) => {
                let given = [sent.name.is_some(), sent.command.is_some()];
                if given.contains(&true) || sent.description.is_some() || !inputs.is_empty() {
                    return Err("Pull files is built in: give it no \"name\", \"command\", \
                            \"description\" or \"inputs\"."
                        .into());
                }
                WhatBody::PullFiles
            }
            (Some(change), None) => {
                if change.trim().is_empty() {
                    return Err("Say which command to change, by name or id, in \"change\".".into());
                }
                WhatBody::Change {
                    change,
                    name: sent.name,
                    command: sent.command,
                    description: sent.description,
                    inputs,
                }
            }
            (None, None) => {
                let (Some(name), Some(command)) = (sent.name, sent.command) else {
                    return Err(
                        "A new command needs a \"name\" and a \"command\" to run. To change \
                            one there, say which in \"change\"."
                            .into(),
                    );
                };
                WhatBody::New {
                    name,
                    command,
                    description: sent.description.unwrap_or_default(),
                    inputs,
                }
            }
        }
    };
    let item = ItemBody {
        project: sent.project,
        note: sent.note,
        what,
    };
    // The other computer holds it to the same rules; saying so here is
    // sooner, and names the field.
    if let Some(why) = item_words(&item.proposed(Uuid::nil(), Uuid::nil())) {
        return Err(why);
    }
    Ok(item)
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

impl ItemBody {
    /// The item as it travels, with the project and the command it changes
    /// as the core found them on the other computer.
    pub fn proposed(&self, project: ProjectId, command: CommandId) -> ProposedItem {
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
            WhatBody::Change {
                name,
                command: line,
                description,
                inputs,
                ..
            } => Proposed::Change {
                command,
                label: name.clone(),
                line: line.clone(),
                description: description.clone(),
                inputs: inputs.clone(),
            },
            WhatBody::Delete(_) => Proposed::Delete { command },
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

#[cfg(test)]
#[path = "proposal_body_tests.rs"]
mod tests;
