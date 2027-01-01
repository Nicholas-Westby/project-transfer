//! Proposed commands. A program on a paired computer proposes new remote
//! commands, or changes to ones this computer runs for that computer, and
//! this computer's user accepts or rejects each. Nothing changes here until
//! they accept, and then what runs is the text they saw, by its hash, as
//! for any remote command (`remote_commands`).
//!
//! What a proposal brings is the other computer's to choose, so it is held
//! to the same rules here whatever that computer checked first (`check`),
//! and one computer can't fill the window with them (`limits`). The files
//! of this module are the rules and what is kept; the core takes them in,
//! answers for them and acts on what the user decides.

mod after;
mod book;
mod chains;
mod chars;
mod check;
mod decide;
pub mod ended;
pub mod fold;
pub mod groups;
mod held;
pub mod ignores;
mod layout;
mod limits;
mod options;
mod parts;
mod quiet;
mod revision;
mod sent;
mod shown_chain;
pub(crate) mod text;
mod types;
mod wire;
mod words;

pub use after::{Mark, after, line_marks, shown_hash};
pub use book::{Book, FILE};
pub use chains::{ChainChange, NewChain, Runs, projects_run_in};
pub use chars::{MAX_MARKS, alike, hides};
pub(crate) use chars::{blank, is_mark, shows, shows_nothing, stacked, taken_for, unseen};
pub use check::{Here, count, take_in, words as item_words};
pub use decide::{Decide, Decision, Shown, command, offered, shown, taken};
pub use held::{Between, Held, both_have};
pub use ignores::IgnoreEdit;
pub use layout::{Layout, Layouts, ToldGroup, ToldRow, layouts};
pub use limits::{Later, room};
pub use options::{MAX_EVERY_S, Options, group_here};
pub use quiet::Quiet;
pub use revision::Revision;
pub use sent::{Kind, Sent, SentItem};
pub use shown_chain::{Lets, ShownChain, placed};
pub use text::{
    MAX_LABEL_CHARS, MAX_NOTE_CHARS, MAX_PREFERENCES_CHARS, MAX_REASON_CHARS, MAX_REPLY_CHARS,
    MAX_TEXT_BYTES, long_label, tidy, tidy_label, tidy_preferences, tidy_reply,
};
pub use types::{current, required_name, resolve, type_names};
pub use wire::{Answer, Heard, ItemProblem, Named, NamedTask, Proposed, ProposedItem};
pub use words::{command_name, item_name, kinds_said, off};

use crate::command_text::CommandText;
use crate::input_types::TypedInput;
use crate::model::{CommandId, InstanceId, Project, ProjectId};
use serde::{Deserialize, Serialize};

pub type ProposalId = uuid::Uuid;

/// The most items one proposal holds.
pub const MAX_ITEMS: usize = 10;
/// The most proposals this computer takes in from one computer in an hour.
pub const PER_HOUR: usize = 10;
pub const HOUR_MS: i64 = 60 * 60 * 1000;
/// How long a decided proposal is remembered, for whoever asks about it.
pub const KEEP_DECIDED_MS: i64 = 24 * HOUR_MS;
/// How often to ask about a proposal still waiting, as a hint to programs
/// and as the window does.
pub const ASK_AGAIN_SECS: u64 = 30;

/// Where an item of a proposal stands.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum State {
    Waiting,
    /// The command it made or changed.
    Accepted {
        command: CommandId,
    },
    /// Accepted, and no command came of it: edits of groups, as this was
    /// called at first, or of ignore rules.
    #[serde(rename = "GroupsAccepted")]
    Applied,
    Rejected,
    /// The computer that proposed it took it back before it was decided.
    Withdrawn,
    /// This computer's user turned proposals off while it waited.
    TurnedAway,
}

impl State {
    pub fn waiting(self) -> bool {
        self == State::Waiting
    }

    /// As the control API says it.
    pub fn word(self) -> &'static str {
        match self {
            State::Waiting => "waiting",
            State::Accepted { .. } | State::Applied => "accepted",
            State::Rejected => "rejected",
            State::Withdrawn => "withdrawn",
            State::TurnedAway => "turned_away",
        }
    }
}

/// A new command as it would be saved here.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct NewCommand {
    pub label: String,
    pub line: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub types: Vec<TypedInput>,
}

impl NewCommand {
    pub fn text(&self) -> CommandText {
        CommandText {
            confirm: false,
            minimum_s: None,
            local: Default::default(),
            label: self.label.clone(),
            line: self.line.clone(),
            description: self.description.clone(),
            types: self.types.clone(),
        }
    }
}

/// The parts of a command a change gives anew. What it leaves out stays.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Change {
    pub command: CommandId,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub line: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// The inputs it gives a type, each by its variable. The others keep
    /// the one they have.
    #[serde(default)]
    pub types: Vec<TypedInput>,
}

/// What an item asks for, its types as this computer's own.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum What {
    Groups(groups::Plan),
    Ignores(IgnoreEdit),
    New(NewCommand),
    Change(Change),
    NewChain(NewChain),
    ChangeChain(ChainChange),
    Delete {
        command: CommandId,
        label: String,
    },
    /// Pull files for the project, for the computer that proposes it alone.
    PullFiles,
    PushFiles,
    Environment,
}

impl What {
    /// The built-in command it asks for: what that is saved as, and its
    /// name.
    pub fn built_in(&self) -> Option<(&'static str, &'static str)> {
        use crate::remote_commands as built_in;
        Some(match self {
            What::PullFiles => (built_in::PULL_FILES, built_in::PULL_FILES_LABEL),
            What::PushFiles => (built_in::PUSH_FILES, built_in::PUSH_FILES_LABEL),
            What::Environment => (built_in::ENVIRONMENT, built_in::ENVIRONMENT_LABEL),
            _ => return None,
        })
    }
}

/// One item of a proposal this computer took in.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub project: ProjectId,
    /// The other computer's words about it, on one line, where that is an
    /// older version, which asks programs for no reason.
    #[serde(default)]
    pub note: String,
    /// Why the program there proposes it, on one line.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
    pub what: What,
    #[serde(default, skip_serializing_if = "Options::is_empty")]
    pub options: Options,
    pub state: State,
    /// Why it could not be accepted, when the user last tried. Not kept.
    #[serde(skip)]
    pub problem: Option<String>,
}

impl Item {
    pub fn kind(&self) -> Kind {
        match self.what {
            What::Groups(_) => Kind::Groups,
            What::Ignores(_) => Kind::Ignores,
            What::New(_) => Kind::New,
            What::Change(_) => Kind::Change,
            What::NewChain(_) => Kind::NewChain,
            What::ChangeChain(_) => Kind::ChangeChain,
            What::Delete { .. } => Kind::Delete,
            What::PullFiles => Kind::PullFiles,
            What::PushFiles => Kind::PushFiles,
            What::Environment => Kind::Environment,
        }
    }
}

/// A proposal a paired computer made to this one.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Received {
    pub id: ProposalId,
    pub from: InstanceId,
    /// Its name when the proposal came, for when it is renamed or gone.
    pub from_name: String,
    pub at_ms: i64,
    pub items: Vec<Item>,
    /// This computer's user's answer to the program, if any.
    #[serde(default)]
    pub reply: String,
    /// When its last waiting item was decided or withdrawn.
    #[serde(default)]
    pub done_at_ms: Option<i64>,
}

impl Received {
    pub fn waiting(&self) -> bool {
        self.items.iter().any(|i| i.state.waiting())
    }

    /// What the computer that proposed it hears when it asks, its items
    /// named as `projects` name them now.
    pub fn heard(&self, projects: &[Project]) -> Heard {
        let about = self.items.iter().map(|i| SentItem {
            kind: i.kind(),
            project: i.project,
            project_name: projects
                .iter()
                .find(|p| p.id == i.project)
                .map_or_else(String::new, |p| p.name.clone()),
            name: match &i.what {
                // The name a command has now is that computer's to know
                // only while the command runs for it.
                What::Change(Change { command: id, .. })
                | What::ChangeChain(ChainChange { command: id, .. }) => {
                    match offered(projects, i, *id, self.from) {
                        Some(cmd) => cmd.label.clone(),
                        None if command(projects, i, *id).is_some() => {
                            "A command that no longer runs for this computer".into()
                        }
                        None => "A command that is gone".into(),
                    }
                }
                What::Delete { label, .. } => label.clone(),
                // So is the name that its user gave a new one.
                What::New(NewCommand { label, .. }) | What::NewChain(NewChain { label, .. }) => {
                    let saved = match i.state {
                        State::Accepted { command } => offered(projects, i, command, self.from),
                        _ => None,
                    };
                    saved.map_or(label, |c| &c.label).clone()
                }
                _ => command_name(i, projects),
            },
            command: match (&i.what, i.state) {
                (_, State::Accepted { command }) => Some(command),
                (What::Change(c), _) => Some(c.command),
                (What::ChangeChain(c), _) => Some(c.command),
                (What::Delete { command, .. }, _) => Some(*command),
                _ => None,
            },
            state: i.state,
        });
        Heard {
            items: self.items.iter().map(|i| i.state).collect(),
            reply: self.reply.clone(),
            about: about.collect(),
        }
    }

    /// Once nothing of it waits: marks it done with, and lets go of what
    /// it proposed, as all that is said of it from then on is its items'
    /// names and states, and its limits count it by when it came.
    pub fn finish(&mut self, now_ms: i64) {
        if self.waiting() {
            return;
        }
        self.done_at_ms.get_or_insert(now_ms);
        for item in &mut self.items {
            item.note.clear();
            item.reason.clear();
            item.options = Options::default();
            match &mut item.what {
                What::Groups(plan) => *plan = Default::default(),
                What::Ignores(edit) => *edit = Default::default(),
                What::New(n) => {
                    n.line.clear();
                    n.description.clear();
                    n.types.clear();
                }
                What::Change(c) => {
                    (c.line, c.description) = (None, None);
                    c.types.clear();
                }
                What::NewChain(n) => {
                    n.description.clear();
                    n.steps = Default::default();
                }
                What::ChangeChain(c) => (c.description, c.steps) = (None, None),
                What::PullFiles | What::PushFiles | What::Environment | What::Delete { .. } => {}
            }
        }
    }
}

#[cfg(test)]
mod tests;
