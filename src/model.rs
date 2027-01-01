//! Persisted data types shared by the store, the sync code and the UI.

use crate::input_types::TypedInput;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;

pub type InstanceId = uuid::Uuid;
pub type ProjectId = uuid::Uuid;
pub type FolderId = uuid::Uuid;
pub type CommandId = uuid::Uuid;
pub type SharedCommandId = uuid::Uuid;

pub mod groups;
pub mod outline;
pub mod project_groups;
mod settings;
pub use settings::{
    ControlApi, ControlTransfers, InstanceSettings, ListWidth, ProjectSort, TextSize, ThemeChoice,
    Watch,
};
mod choices;
pub use choices::{AwaySounds, CommandView, RemoteTimeout, Sounds, TakeProposals};

/// What a transfer button does: push, pull, or sync, which does one of the
/// two.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum TransferKind {
    Push,
    Pull,
    Sync,
}

/// A transfer started on this computer, as the Dock menu repeats it.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LastStarted {
    pub kind: TransferKind,
    pub project: ProjectId,
    pub peer: InstanceId,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Permissions {
    pub may_push_to_me: bool,
    pub may_pull_from_me: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Peer {
    pub id: InstanceId,
    pub name: String,
    /// What `identity::fingerprint_of` makes of the peer's two public keys.
    pub fingerprint: String,
    /// What this instance allows the peer to do.
    pub allows: Permissions,
    /// What the peer said it allows us, as last reported.
    pub granted: Permissions,
    pub last_address: Option<SocketAddr>,
    /// The paired computer that passes connections to this peer along, for
    /// a peer this computer can't reach directly.
    #[serde(default)]
    pub via: Option<InstanceId>,
}

impl Peer {
    /// Paired by a version of the app that knew other keys, which nobody
    /// can prove to hold any more. Pairing again puts the new ones in their
    /// place; what goes by its id, such as the commands it may run here,
    /// stays.
    pub fn must_pair_again(&self) -> bool {
        crate::identity::is_older(&self.fingerprint)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Folder {
    pub id: FolderId,
    pub name: String,
    pub local_path: Option<PathBuf>,
}

/// What a computer runs. It travels with folder scans and commands, so a
/// version that doesn't know a new value can't read them: adding one means
/// a new `PROTOCOL_VERSION`.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Os {
    MacOs,
    Windows,
    Linux,
}

impl Os {
    pub fn current() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::MacOs
        } else {
            // Other unix systems share what matters here with Linux: disks
            // that tell case apart, and names kept as written.
            Os::Linux
        }
    }

    /// Whether its disks usually take two names differing only by case as
    /// one, as Macs and Windows PCs do. Linux keeps them apart.
    pub fn ignores_case(self) -> bool {
        self != Os::Linux
    }

    /// As people write it.
    pub fn name(self) -> &'static str {
        match self {
            Os::MacOs => "macOS",
            Os::Windows => "Windows",
            Os::Linux => "Linux",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Command {
    pub id: CommandId,
    /// Set for a chain of other commands, whose own text is empty. Local
    /// only: transfers strip this in both directions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain: Option<crate::chain::Chain>,
    pub label: String,
    pub line: String,
    /// What it is for, or nothing. An older version of the app keeps
    /// commands without it, so an edit made there clears it everywhere.
    #[serde(default)]
    pub description: String,
    /// What each of its inputs may be given (`input_types`). An input
    /// without an entry takes any text. Dropped by an older version, as
    /// the description is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub input_types: Vec<TypedInput>,
    pub created_on: Os,
    pub updated_at_ms: i64,
    pub deleted: bool,
    /// Local only: the network layer strips this before sending a command.
    #[serde(default)]
    pub last_run_hash: Option<String>,
    /// Show the script for every local run. Never taken from a peer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub confirm: bool,
    /// Minimum time between starts in this project, on this computer only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_s: Option<std::num::NonZeroU32>,
    /// The shared command this one follows. A linked command always carries
    /// that command's text too, so it still runs where the shared one is
    /// unknown, such as on an older version.
    #[serde(default)]
    pub linked_to: Option<SharedCommandId>,
    /// Local only: set while this computer runs the command for others
    /// (`remote_commands`). It then stays on this computer, and nothing
    /// another computer sends ever sets or changes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<RemoteRuns>,
}

/// Who may ask to run a command on this computer, and
/// the text they may run.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RemoteRuns {
    /// Host settings are stripped together with grants before transfer.
    #[serde(default, skip_serializing_if = "crate::command_text::Local::empty")]
    pub local: crate::command_text::Local,
    /// A fresh decision by this computer's user for each invocation.
    #[serde(default)]
    pub gated: bool,
    /// The paired computers this computer's user ticked.
    pub computers: Vec<InstanceId>,
    /// `commands::command_hash` of the text that user allowed. Text that
    /// changed any other way than by their own edit is run for no one.
    pub allowed_hash: String,
    /// Set for a command the app has built in, which runs no text: what
    /// it does instead, by name (`remote_commands::PULL_FILES`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builtin: Option<String>,
    /// For a chain, whose `allowed_hash` is of its steps: the text of each
    /// of its commands that user allowed with it (`chain::shared`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<crate::chain::AllowedText>,
    /// For Continuous push and Continuous pull: the computer it works with
    /// (`remote_commands::Continuous`). It gives that computer nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<InstanceId>,
    /// For the same two: after how many minutes without a change it stops
    /// by itself. None is what goes unless chosen, 0 is never.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stops_after: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum LocalShare {
    /// A step without a project refers to a shared script by its id here,
    /// resolved to a command in the destination. One with a project runs
    /// that project's command, wherever the chain is.
    Chain(crate::chain::Chain),
    /// Also hide the script in remote offers.
    Hidden,
    /// Kept here when sharing a chain or revealing a previously hidden script.
    Step,
}

/// A command any project can add, linked so it follows every edit, or as a
/// separate copy. Only public entries travel during a command exchange.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SharedCommand {
    /// Local library entries never take part in a command exchange.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local: Option<LocalShare>,
    pub id: SharedCommandId,
    pub label: String,
    pub line: String,
    /// As for a `Command`.
    #[serde(default)]
    pub description: String,
    /// As for a `Command`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub input_types: Vec<TypedInput>,
    pub created_on: Os,
    pub updated_at_ms: i64,
    /// Kept as a marker so the deletion reaches other computers.
    pub deleted: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum Direction {
    Push,
    Pull,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TransferRecord {
    pub at_ms: i64,
    pub peer: InstanceId,
    pub direction: Direction,
    pub files: u64,
    /// The peer started it and this computer answered, so `direction` is
    /// the peer's: a push by the peer landed here.
    #[serde(default)]
    pub by_peer: bool,
}

/// What both computers held when a transfer this computer started ended,
/// for the next one between them: each folder's files as fingerprints
/// (see `transfer::baseline`). Kept in a file of its own for each computer
/// rather than with the project, as it grows with the folders.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Baselines {
    pub peer: InstanceId,
    /// The `at_ms` of the transfer's record, which a later transfer replaces.
    pub at_ms: i64,
    pub folders: HashMap<FolderId, Vec<u64>>,
    /// Where each of them was then, on this computer and on `peer`. Missing
    /// from older versions.
    #[serde(default)]
    pub places: HashMap<FolderId, [String; 2]>,
    /// Files that a transfer was bringing to this computer and to `peer`, or
    /// taking away from it, as it broke off. Nobody knows whether they went:
    /// only what that computer has now is held by both.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub underway: HashMap<FolderId, [Vec<u64>; 2]>,
}

impl Baselines {
    pub fn none(peer: InstanceId) -> Baselines {
        Baselines {
            peer,
            at_ms: 0,
            folders: HashMap::new(),
            places: HashMap::new(),
            underway: HashMap::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    pub folders: Vec<Folder>,
    /// The folder shown first; commands run in it.
    pub primary: FolderId,
    pub commands: Vec<Command>,
    pub last_transfer: Option<TransferRecord>,
    #[serde(default)]
    pub description: Description,
}

/// Free text about a project. It travels with the project on a transfer,
/// and the newer edit wins, so pushing never undoes a later edit there.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Description {
    pub text: String,
    /// When it was last edited; 0 for never.
    pub at_ms: i64,
}

/// Long enough for notes, short enough to stay a description. Held to on
/// every way in, the other computer included.
pub const MAX_DESCRIPTION_CHARS: usize = 4000;

impl Description {
    /// `other` when it was edited later than this one, cut to length.
    pub fn newer(&self, other: &Description) -> Description {
        if other.at_ms > self.at_ms {
            Description {
                text: other.text.chars().take(MAX_DESCRIPTION_CHARS).collect(),
                at_ms: other.at_ms,
            }
        } else {
            self.clone()
        }
    }

    /// Whether this one, sent over, would change `dest`'s text.
    pub fn replaces(&self, dest: &Description) -> bool {
        self.at_ms > dest.at_ms && self.text != dest.text
    }

    /// An edit made now. Stamped after the one it replaces even when this
    /// computer's clock is behind the one that made that, so an edit made
    /// after seeing the other computer's text always wins over it.
    pub fn edited(text: &str, previous: &Description, now_ms: i64) -> Description {
        Description {
            text: text.chars().take(MAX_DESCRIPTION_CHARS).collect(),
            at_ms: now_ms.max(previous.at_ms + 1),
        }
    }
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
