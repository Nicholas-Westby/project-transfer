//! The fields of a proposed item as a program sends them, and which of
//! them go together.

use super::chains;
use super::proposal_inputs::inputs;
use super::proposal_item::WhatBody;
use super::proposal_options::SentRules;
use crate::proposals::text::NO_REASON;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::num::NonZeroU32;

/// Unknown fields are refused, so a misspelt one is said, not ignored.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SentItem {
    pub project: String,
    pub create_project: Option<bool>,
    pub edit_project: Option<bool>,
    pub add_folder: Option<bool>,
    #[serde(default)]
    pub reason: Option<String>,
    /// What `reason` was called at first.
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub inputs: Map<String, Value>,
    #[serde(default)]
    pub chain: Option<Value>,
    #[serde(default)]
    pub change: Option<String>,
    #[serde(default)]
    pub delete: Option<String>,
    #[serde(default)]
    pub pull_files: Option<bool>,
    #[serde(default)]
    pub push_files: Option<bool>,
    #[serde(default)]
    pub environment: Option<bool>,
    pub groups: Option<Vec<crate::model::groups::Change>>,
    pub ignores: Option<SentRules>,
    // Named here one by one: `flatten` would take unknown fields too.
    pub require_approval: Option<bool>,
    pub rate_limit_seconds: Option<NonZeroU32>,
    pub hide_script: Option<bool>,
    pub run_directly: Option<bool>,
    pub group: Option<String>,
}

/// Whether the fields of `item` can stand beside each other, before what is
/// in them is read.
pub(super) fn fits(item: &Value) -> Result<(), String> {
    let Some(fields) = item.as_object() else {
        return Err("An item is an object, such as {\"project\": ..., \"name\": ...}.".into());
    };
    let more_than = |taken: &[&str]| {
        let known = |k: &str| matches!(k, "project" | "reason" | "note") || taken.contains(&k);
        fields.keys().any(|k| !known(k))
    };
    for (action, keys) in [
        ("create_project", &["create_project", "description"][..]),
        (
            "edit_project",
            &["edit_project", "name", "description", "add_folder"][..],
        ),
    ] {
        if let Some(value) = fields.get(action) {
            if value != true
                || more_than(keys)
                || fields.contains_key("note")
                || fields.get("add_folder").is_some_and(|f| f != true)
            {
                return Err(format!(
                    "Give {action} set to true, project, reason and only these fields: {}.",
                    keys.join(", ")
                ));
            }
            return Ok(());
        }
    }
    if fields.contains_key("add_folder") {
        return Err("Use add_folder with edit_project.".into());
    }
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
    let limits = ["environment", "require_approval", "rate_limit_seconds"];
    if let Some(environment) = fields.get("environment")
        && (environment != true || more_than(&limits))
    {
        return Err(
            "To propose Environment, give only project, environment set to true and an \
             optional reason, require_approval or rate_limit_seconds."
                .into(),
        );
    }
    Ok(())
}

/// The reason a program gives. A `note`, as this was called while it could
/// say no more than what changes, still does for something new.
pub(super) fn reason(
    reason: Option<String>,
    note: Option<String>,
    changes: bool,
) -> Result<String, String> {
    match (reason, note) {
        (Some(_), Some(_)) => {
            Err("\"reason\" has taken the place of \"note\". Give only \"reason\".".into())
        }
        (None, Some(_)) if changes => Err(NO_REASON.into()),
        (reason, note) => Ok(reason.or(note).unwrap_or_default()),
    }
}

pub(super) fn what(sent: SentItem) -> Result<WhatBody, String> {
    let create = sent.create_project == Some(true);
    if create || sent.edit_project == Some(true) {
        return Ok(WhatBody::Project(crate::proposals::ProjectEdit {
            create,
            name: if create {
                Some(sent.project)
            } else {
                sent.name
            },
            description: sent.description,
            add_folder: sent.add_folder == Some(true),
        }));
    }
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
    if sent.environment == Some(true) {
        return Ok(WhatBody::Environment);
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
