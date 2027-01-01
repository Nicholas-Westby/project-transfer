//! A proposal as it travels between two computers, and what the computer
//! it goes to answers. Every part of it is the proposing computer's to
//! choose: the receiving one takes nothing in before `check` has.

use super::{IgnoreEdit, Options, ProposalId, SentItem, State};
use crate::chain::{Chain, Task, Written};
use crate::model::{CommandId, ProjectId};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// One item of a proposal.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ProposedItem {
    pub project: ProjectId,
    /// What a program on an older version says it is for, or what it
    /// changed, on one line. The reason, for a receiver of such a version.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Why the program proposes it, on one line. Only for a receiver that
    /// knows it (`Status::proposal_reasons`): an older one takes a change
    /// with a `note` alone.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
    pub what: Proposed,
    /// Only for a receiver that knows them (`Status::proposal_options`):
    /// an older one would leave them out and say nothing.
    #[serde(default, skip_serializing_if = "Options::is_empty")]
    pub options: Options,
}

/// What an item asks the receiving computer's user for. Input types go by
/// name, an id of the app's own or the name of a type the receiving
/// computer's user made, which that computer looks up among its own.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum Proposed {
    Project(super::ProjectEdit),
    Groups(Vec<crate::model::groups::Change>),
    /// Edits to the project's own ignore rules there. Only for a receiver
    /// that knows `ProposedItem::options`, as it does this.
    Ignores(IgnoreEdit),
    /// A new command, to run there for the computer that proposes it.
    New {
        label: String,
        line: String,
        #[serde(default)]
        description: String,
        /// (variable, type name) for each input given a type.
        #[serde(default)]
        inputs: Vec<(String, String)>,
    },
    /// New parts for a command the receiving computer runs for the
    /// proposing one. What is left out stays as it is.
    Change {
        command: CommandId,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        line: Option<String>,
        #[serde(default)]
        description: Option<String>,
        #[serde(default)]
        inputs: Vec<(String, String)>,
    },
    /// A new chain, to run there for the computer that proposes it.
    NewChain {
        label: String,
        #[serde(default)]
        description: String,
        steps: Chain<Named>,
    },
    /// The same for a chain that the receiving computer runs for the
    /// proposing one. What is left out stays as it is.
    ChangeChain {
        command: CommandId,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        description: Option<String>,
        #[serde(default)]
        steps: Option<Chain<Named>>,
    },
    Delete {
        command: CommandId,
    },
    /// The built-in Pull files for the project, for the proposing computer.
    PullFiles,
    PushFiles,
    /// Only for a receiver that knows `ProposedItem::reason`, as it does
    /// this.
    Environment,
}

/// The command that a step of a proposed chain runs: by its name on the
/// receiving computer, its id or the name an earlier item gives a new one.
///
/// Its project, by name or id, only where that isn't the chain's own, and
/// only for a receiver that knows `ProposedItem::options`, as it does this:
/// an older one reads past it, and would run a command of that name in the
/// chain's own project.
///
/// Or `built_in`, with what the app calls it as the name, only for a
/// receiver that knows `ProposedItem::reason`, as it does this.
#[derive(Debug, Clone, PartialEq)]
pub struct Named {
    pub name: String,
    pub project: Option<String>,
    pub built_in: Option<NamedTask>,
}

/// What the receiving computer's app is to do for a step itself.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct NamedTask {
    pub task: Task,
    /// The computer it is with, by name, where that isn't the proposing
    /// one: only one that the chain has such steps for already.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<String>,
    /// `BuiltIn::over`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub over: bool,
}

impl From<&str> for Named {
    /// A command of the chain's own project.
    fn from(name: &str) -> Named {
        Named {
            name: name.into(),
            project: None,
            built_in: None,
        }
    }
}

impl From<NamedTask> for Named {
    fn from(asked: NamedTask) -> Named {
        Named {
            name: asked.task.title(asked.with.as_deref()),
            project: None,
            built_in: Some(asked),
        }
    }
}

impl Written for Named {
    type As = String;
    type Of = String;
    type App = NamedTask;

    fn written(&self) -> (Cow<'_, String>, Option<&String>, Option<&NamedTask>) {
        let name = Cow::Borrowed(&self.name);
        (name, self.project.as_ref(), self.built_in.as_ref())
    }

    fn read(name: String, project: Option<String>, built_in: Option<NamedTask>) -> Named {
        Named {
            name,
            project,
            built_in,
        }
    }
}

/// What the receiving computer says to a proposal.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum Answer {
    /// Its user sees it now. Nothing changes until they accept.
    Taken { id: ProposalId },
    /// Nothing was taken in: why, and what is wrong with each item that
    /// is, if it is about items.
    Bad {
        reason: String,
        problems: Vec<ItemProblem>,
    },
    /// Over a limit: nothing was taken in. `retry_after_s` is when one may
    /// be, or how soon to ask again where that depends on the user.
    Later {
        reason: String,
        retry_after_s: u64,
        /// The proposal still waiting, when that is the limit.
        waiting: Option<ProposalId>,
    },
    /// Its user doesn't take proposals.
    Off { reason: String },
}

/// What is wrong with one item, by its place in the proposal from 0.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ItemProblem {
    pub item: usize,
    pub problem: String,
}

/// Where a proposal stands, as the receiving computer tells the one that
/// made it: each item in the order sent, and its user's reply.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Heard {
    pub items: Vec<State>,
    /// Its user's reply, followed by why they rejected single items: a
    /// version that knows no reason for one shows its program this alone.
    #[serde(default)]
    pub reply: String,
    /// The reply by itself, where `reply` has more than that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_reply: Option<String>,
    /// Each item as the receiving computer names it, for the computer
    /// that made the proposal and lost what it sent, such as when the
    /// connection dropped before the answer came.
    #[serde(default)]
    pub about: Vec<SentItem>,
}

#[cfg(test)]
#[path = "wire_tests.rs"]
mod tests;
