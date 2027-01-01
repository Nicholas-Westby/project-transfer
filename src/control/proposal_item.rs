//! One item of a proposal as a program writes it: a command or a chain to
//! add, change or delete, or a project whose files it asks to copy.

use super::proposal_options::SentOptions;
use super::proposal_sent::{SentItem, fits, reason, what};
use crate::chain::Chain;
use crate::model::{CommandId, ProjectId};
use crate::proposals::{IgnoreEdit, Named, Options, Proposed, ProposedItem, item_words};
use serde_json::Value;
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
    Project(crate::proposals::ProjectEdit),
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
    Environment,
}

impl ItemBody {
    pub fn read(item: Value) -> Result<ItemBody, String> {
        fits(&item)?;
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
        let changes = sent.edit_project.is_some()
            || sent.change.is_some()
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
            WhatBody::Project(edit) => Proposed::Project(edit.clone()),
            WhatBody::Groups(edits) => Proposed::Groups(edits.clone()),
            WhatBody::Ignores(edit) => Proposed::Ignores(edit.clone()),
            WhatBody::PullFiles => Proposed::PullFiles,
            WhatBody::PushFiles => Proposed::PushFiles,
            WhatBody::Environment => Proposed::Environment,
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
