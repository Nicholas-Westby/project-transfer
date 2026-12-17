//! A proposal as it travels between two computers, and what the computer
//! it goes to answers. Every part of it is the proposing computer's to
//! choose: the receiving one takes nothing in before `check` has.

use super::{ProposalId, SentItem, State};
use crate::chain::Chain;
use crate::model::{CommandId, ProjectId};
use serde::{Deserialize, Serialize};

/// One item of a proposal.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ProposedItem {
    pub project: ProjectId,
    /// What the program says it is for, or what it changed, on one line.
    #[serde(default)]
    pub note: String,
    pub what: Proposed,
}

/// What an item asks the receiving computer's user for. Input types go by
/// name, an id of the app's own or the name of a type the receiving
/// computer's user made, which that computer looks up among its own.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum Proposed {
    Groups(Vec<crate::model::groups::Change>),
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
    /// A new chain, to run there for the computer that proposes it. Each
    /// step names the command it runs, by its name there, its id or the
    /// name an earlier item gives a new one.
    NewChain {
        label: String,
        #[serde(default)]
        description: String,
        steps: Chain<String>,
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
        steps: Option<Chain<String>>,
    },
    Delete {
        command: CommandId,
    },
    /// The built-in Pull files for the project, for the proposing computer.
    PullFiles,
    PushFiles,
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
    #[serde(default)]
    pub reply: String,
    /// Each item as the receiving computer names it, for the computer
    /// that made the proposal and lost what it sent, such as when the
    /// connection dropped before the answer came.
    #[serde(default)]
    pub about: Vec<SentItem>,
}

#[cfg(test)]
#[path = "wire_tests.rs"]
mod tests;
