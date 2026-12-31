//! What some answers carry: a folder as the answering computer sees it, and
//! the projects and computers it tells about. And the signals on a parked
//! connection.

use crate::chain::Outline;
use crate::input_types::TypedInput;
use crate::manifest::Manifest;
use crate::model::{CommandId, Description, FolderId, InstanceId, Os, ProjectId};
use crate::run_files::{self, FileInput};
use serde::{Deserialize, Serialize};

/// A folder as the responder sees it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct FolderScan {
    pub manifest: Manifest,
    /// For display only; never used to resolve a path.
    pub path: String,
    pub exists: bool,
    /// False when the responder has no path stored for the folder and
    /// `path` is where a push would create it.
    pub set_up: bool,
    pub os: Os,
    /// What both computers held when their last transfer ended (see
    /// `transfer::baseline`), when asked for and the responder started that
    /// transfer. Older versions never send it.
    #[serde(default)]
    pub baseline: Option<Vec<u64>>,
    /// Where the folder was then, on the asking computer and on this one.
    /// Older versions don't say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline_at: Option<[String; 2]>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ProjectSummary {
    pub id: ProjectId,
    pub name: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Reachable {
    pub id: InstanceId,
    pub name: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct RemoteProject {
    pub name: String,
    pub folders: Vec<RemoteFolder>,
    pub primary: FolderId,
    /// Missing from computers that don't have descriptions yet.
    #[serde(default)]
    pub description: Description,
    /// Whether the answering computer's latest transfer of this project
    /// was with the asking one. Missing from older versions.
    #[serde(default)]
    pub last_with_you: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct RemoteFolder {
    pub id: FolderId,
    pub name: String,
    /// For display only; never used to resolve a path.
    pub path: Option<String>,
    /// As `Request::Manifest::home_hint`, from the answering computer.
    #[serde(default)]
    pub home_hint: Option<String>,
    /// `path` with `~` for the answering computer's home, for display.
    #[serde(default)]
    pub shown: Option<String>,
}

/// A command the answering computer runs for the asking one: what the
/// asking one sees of it. It runs only where it is kept, and only that
/// computer's user changes it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct RemoteCommand {
    #[serde(default)]
    pub gated: bool,
    pub project: ProjectId,
    pub project_name: String,
    pub id: CommandId,
    pub label: String,
    /// The text it runs, to read: a run names the command, never a text.
    pub line: String,
    #[serde(default)]
    pub description: String,
    /// What each input must be, for the asking computer to show and to
    /// check early. The answering computer checks again from its own copy.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub input_types: Vec<TypedInput>,
    /// What the answering computer runs, whose shell the text is for.
    pub os: Os,
    /// Set for a command the app has built in, such as Pull files: there
    /// is no text to run, and asking for it is not a run. An older
    /// version drops this and shows a command with nothing in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builtin: Option<String>,
    /// Set for one the app has built in that runs as any other command
    /// does, such as Environment. `line` is what does the same in a
    /// terminal, for an older version: that drops this, and takes every
    /// `builtin` it doesn't know for Pull files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    /// Set for a chain of commands, whose own `line` is empty: all that a
    /// run of it would do. `RunRemote` names its stamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain: Option<Outline>,
}

impl RemoteCommand {
    /// Which built-in command it is, if one.
    pub fn built_in(&self) -> Option<&str> {
        self.app.as_deref().or(self.builtin.as_deref())
    }

    /// Its inputs that take files, or those of every step of a chain.
    pub fn file_inputs(&self) -> Vec<FileInput> {
        match &self.chain {
            Some(outline) => outline.chain.file_inputs(),
            None => run_files::file_inputs(&self.line, &self.input_types),
        }
    }
}

/// What one computer asks another to run.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct RunOf {
    pub project: ProjectId,
    pub command: CommandId,
    /// For a chain, the stamp of its outline as whoever asks saw it. The
    /// receiver runs it only while that is still the chain it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain: Option<String>,
    /// The value for each input, by variable, or for one of a chain by
    /// `chain::key`; "" for one that takes files.
    pub inputs: Vec<(String, String)>,
}

/// How a step of a chain went, one of the times it ran.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct StepRun {
    /// Its number in the chain, such as "2.1".
    pub step: String,
    /// The name of the command it runs.
    pub run: String,
    /// The name of that command's project, where it isn't the chain's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// Which time this was in the chain's run, from 1.
    #[serde(rename = "try")]
    pub nth: u32,
    /// None when it could not start or something stopped it.
    pub exit_code: Option<i32>,
    /// None when it could not start.
    pub duration_ms: Option<u64>,
}

/// A file that goes with a run, as `RunRemote` announces it. Its bytes
/// follow once the receiver answers `TakeFiles`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SentFile {
    /// The input it is for.
    pub var: String,
    /// The file's own name, which its copy keeps. The receiver holds it to
    /// its own rules for names: it is the sender's to choose.
    pub name: String,
    pub size: u64,
}

/// What follows the bytes of the files sent with a run: the sender found
/// each of them as it was when announced, so the command may start. Without
/// it, a file that changed on the way would leave the receiver with all the
/// bytes it was promised, and a command its asker says didn't run.
pub const FILES_END: u8 = b'.';

/// What travels over a parked connection once the host keeps it. Only the
/// host starts an exchange and the guest answers each one, so nothing the
/// guest sends can cross the start of a call back.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parked {
    /// From the host, to check that the guest is still there.
    Ping,
    /// From the host: once the guest answers, the host starts a TLS session
    /// inside this one, as the client.
    Call,
    /// The guest's answer to either.
    Here,
}
