//! Messages exchanged between instances and their length-prefixed framing.

use crate::ignore_rules::IgnoreSpec;
use crate::model::{
    Command, FolderId, InstanceId, Os, Permissions, Project, ProjectId, SharedCommand,
};
use crate::proposals::{Held, ProposalId, ProposedItem};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::IpAddr;

#[path = "protocol_framing.rs"]
mod framing;
pub use framing::{TooLong, read_msg, read_msg_limited, write_msg};

#[path = "protocol_kind.rs"]
mod kind;
#[path = "protocol_plain.rs"]
mod plain;
#[path = "protocol_response.rs"]
mod response;
#[path = "protocol_types.rs"]
mod types;
pub use response::Response;
pub use types::{
    FILES_END, FolderScan, Parked, ProjectSummary, Reachable, RemoteCommand, RemoteFolder,
    RemoteProject, RunOf, SentFile, StepRun,
};

/// 6 made the key exchange post-quantum, and what computers prove who they are
/// with, so version 5 can't connect at all and never compares numbers
/// (`net::older`). It also lets computers run and propose chains. 5 added
/// `Request::Park`. 4 added `Os::Linux`, which version 3 can't read in a scan
/// or a command.
pub const PROTOCOL_VERSION: u32 = 6;
const MAX_MSG: u32 = 64 * 1024 * 1024;
/// The most of a file one `ReadFile` answer carries, and so the most the
/// file viewer shows of a text, and the largest still.
pub const MAX_PART: u64 = 1024 * 1024;

fn is_start(from: &u64) -> bool {
    *from == 0
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum Request {
    Hello {
        id: InstanceId,
        name: String,
        version: u32,
        /// The port this instance listens on; the connection's own source
        /// port is ephemeral, so the other side cannot call back on it.
        port: u16,
        /// This instance's own addresses, so the other side remembers where
        /// to call back only when the call came straight from one of them.
        /// Defaults to none so an older version still parses and is told to
        /// update.
        #[serde(default)]
        addrs: Vec<IpAddr>,
        /// The paired computer passing this call along, if any: a hint at
        /// how to reach the caller again.
        #[serde(default)]
        via: Option<InstanceId>,
    },
    /// Starts pairing. `commitment` is the hex SHA-256 of the initiator's
    /// nonce, sent before it sees the responder's. `requested` is what the
    /// initiator asks the responder to allow it; `offered` what it allows.
    PairCommit {
        commitment: String,
        requested: Permissions,
        offered: Permissions,
    },
    /// The nonce behind the commitment, in hex. Answered with `PairResult`
    /// once the responder's user has decided.
    PairReveal {
        nonce: String,
    },
    /// Whether the initiator's user confirmed the code. The responder stores
    /// the pairing only after `confirmed: true`.
    PairFinal {
        confirmed: bool,
    },
    Status,
    /// Asks the answering computer to pass this connection along to `to`,
    /// another computer it is paired with. After `Ok`, the bytes both ways
    /// are the caller's own session with `to`, copied untouched.
    Relay {
        to: InstanceId,
    },
    /// Asks the answering computer to keep this connection open and call
    /// this one back through it, as NAT keeps it from calling directly.
    /// After `Ok`, only `Parked` signals travel until a call back starts.
    Park,
    /// Sent only for a built-in advertised as gated.
    ApproveFiles {
        project: ProjectId,
        command: crate::model::CommandId,
    },
    /// Only offered by the Compare project built-in.
    CompareProject {
        project: ProjectId,
        command: crate::model::CommandId,
        from_os: Os,
    },
    /// The caller gives only an aggregate comparison, never a path to scan.
    TransferStatus {
        project: ProjectId,
        command: crate::model::CommandId,
        from_os: Os,
        summary: Option<crate::transfer::status::Summary>,
    },
    ProjectInfo {
        project: ProjectId,
    },
    Manifest {
        project: ProjectId,
        folder: FolderId,
        ignore: IgnoreSpec,
        folder_name: String,
        project_name: String,
        /// Whether the initiator's project has more than one folder, which
        /// decides the default path on a computer that has not set it up.
        multi_folder: bool,
        /// The asking computer's system, so a Mac answers with the spelling that
        /// system expects. Missing from older versions, which get names as stored.
        #[serde(default)]
        from_os: Option<Os>,
        /// The folder's place under the asker's home (see `transfer::home`),
        /// which a computer without a path for it uses when it is free.
        #[serde(default)]
        home_hint: Option<String>,
        /// Ignored folders come back named in `ignored_dirs` rather than
        /// counted, since counting walks all of them; the asker counts the
        /// few a removal needs with `CountFiles`. Older versions don't ask,
        /// and get every one counted.
        #[serde(default)]
        name_ignored_dirs: bool,
        /// A sync asks for the folder's `FolderScan::baseline`.
        #[serde(default)]
        want_baseline: bool,
        /// A check for changes rather than a preview. It comes every few
        /// minutes, so the answering computer logs it only when debugging.
        #[serde(default)]
        check: bool,
        /// For a pass of this continuous push or pull (`Continuous::id`),
        /// which writes over nothing there but what this scan finds
        /// (`transfer::as_scanned`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pass: Option<uuid::Uuid>,
        /// For a pass: the folders' lists will do (`manifest::Reads`), where
        /// the receiver knows nothing against it.
        #[serde(default)]
        quick: bool,
        /// The scan is kept for a push that is bound to it.
        #[serde(default)]
        bound: bool,
    },
    /// Hashes of files in the folder the same connection last scanned, or the
    /// responder's own folder.
    Hashes {
        project: ProjectId,
        folder: FolderId,
        paths: Vec<String>,
    },
    /// The files at any depth in each of `dirs`, folders inside the folder
    /// `Hashes` would read. Answered with `FileCounts`. Sent only to a
    /// computer whose scan named its ignored folders, which knows it.
    CountFiles {
        project: ProjectId,
        folder: FolderId,
        dirs: Vec<String>,
    },
    /// Pull: the reply is `FileHeader` followed by raw bytes.
    GetFile {
        project: ProjectId,
        folder: FolderId,
        rel: String,
    },
    /// A part of a file, to show it: answered with `FilePart` and then
    /// `len` raw bytes, or `Refused`. A version that doesn't know this
    /// request closes the connection instead.
    ReadFile {
        project: ProjectId,
        folder: FolderId,
        rel: String,
        /// The most bytes to send; never more than `MAX_PART` are.
        max: u64,
        /// The byte to start at. Only for a computer whose `Status` has
        /// `pictures`: an older one would send the start of the file again.
        #[serde(default, skip_serializing_if = "is_start")]
        from: u64,
    },
    /// A picture of a file that shows none to the asking computer, such as
    /// a video, made by the computer that has it: answered with `Still` and
    /// then `len` raw bytes, or `Refused`. Only for one whose `Status` has
    /// `pictures`.
    ReadStill {
        project: ProjectId,
        folder: FolderId,
        rel: String,
    },
    /// The sender's project with `local_path` cleared. `expected_path` is
    /// the destination the confirmed preview showed for this folder; the
    /// receiver refuses if its folder is somewhere else now.
    BeginPush {
        project: Project,
        folder: FolderId,
        expected_path: String,
        /// As `Manifest::home_hint`, for each folder that has one.
        #[serde(default)]
        home_hints: HashMap<FolderId, String>,
        /// Chosen files alone are on their way, so none of the project's
        /// other folders gets a place by this.
        #[serde(default)]
        only: bool,
        /// The continuous push that this is a pass of (`Continuous::id`),
        /// for a receiver whose `Status` has `continuous`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pass: Option<uuid::Uuid>,
        /// It writes over nothing there but what this connection's last scan
        /// of the folder found, as nobody looks it over: a chain's step
        /// (`transfer::as_scanned::Bound`). An older version writes over all.
        #[serde(default)]
        bound: bool,
        /// The sender knows `Response::OwnTime`. An older version doesn't
        /// say so, and gets `Ok`.
        #[serde(default)]
        own_times: bool,
    },
    /// Followed by `size` raw bytes.
    PutFile {
        rel: String,
        size: u64,
        mtime_ms: i64,
        exec: bool,
    },
    MakeDir {
        rel: String,
    },
    /// Fixes a file whose content already matches, without sending it.
    SetMtime {
        rel: String,
        mtime_ms: i64,
    },
    MakeSymlink {
        rel: String,
        target: String,
    },
    Remove {
        rel: String,
        is_dir: bool,
    },
    EndPush,
    /// Tells the source of a pull that it finished, so it records it.
    EndPull {
        project: ProjectId,
        files: u64,
        /// Reported for transfer listeners. Older computers sent only files.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        removed: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        failed: Option<u64>,
        /// As `BeginPush::pass`, for a continuous pull.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pass: Option<uuid::Uuid>,
    },
    /// Commands without `last_run_hash`, and every shared command the asker
    /// knows. Older versions send no shared commands, and get `Commands`.
    ExchangeCommands {
        project: ProjectId,
        commands: Vec<Command>,
        #[serde(default)]
        shared: Option<Vec<SharedCommand>>,
    },
    /// The project's details without any files, as in `BeginPush`: the
    /// receiver takes in its folders, description and commands and answers
    /// `ProjectInfo` with what it has now.
    SyncProject {
        project: Project,
        #[serde(default)]
        home_hints: HashMap<FolderId, String>,
    },
    /// Where the receiver keeps one folder of a project, as typed; a
    /// leading `~` is the receiver's home. Nothing on disk changes.
    SetFolderPath {
        project: ProjectId,
        folder: FolderId,
        path: String,
    },
    /// Runs a command the receiver keeps and lets the asker run (those in
    /// its `Status`). It names the command and gives values for the inputs
    /// the stored text names; no text to run ever travels. Answered with
    /// `RemoteStarted` once the command runs, any number of `RemoteLine`,
    /// then `RemoteExit`; or with `Refused` at any point. Hanging up stops
    /// the run. Only for a receiver whose `Status` lists remote
    /// commands: an older version can't read this.
    ///
    /// With `files`, the receiver first answers `TakeFiles`, and then the
    /// bytes of each file follow, in order, and `FILES_END` once every file
    /// is known to have ended where it was said to; or it answers `Refused`. An
    /// input that takes files has "" in `inputs`, which the receiver
    /// doesn't read: a version that doesn't know files gets past it to
    /// say that it can't read the input's type.
    RunRemote {
        #[serde(flatten)]
        run: RunOf,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        files: Vec<SentFile>,
    },
    /// Sent only to a peer advertising notifications in its Status.
    Notify(crate::notifications::Notification),
    Scratchpad(crate::scratchpad::Note),
    /// A note with files, sent only to a peer whose Status has
    /// `scratchpad_files`. It answers `TakeFiles`, and then the bytes of each
    /// file follow, in order, and `FILES_END`, or it answers as it does once
    /// all of it came: with `Scratchpad`.
    ///
    /// With `replaces`, it goes in the place of that note, which the asker
    /// sent earlier, and may have no files. Only for a peer whose Status has
    /// `scratchpad_replace`: an older one would add it as another note.
    ScratchpadFiles {
        note: crate::scratchpad::Note,
        items: Vec<crate::manifest::Entry>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        replaces: Option<uuid::Uuid>,
    },
    RunEvents {
        after: Option<uuid::Uuid>,
        wait: u32,
    },
    /// A continuous push to the receiver, or pull from it, is on
    /// (`net::continuous`). It is held for up to `wait` seconds and answered
    /// with `Continuous`, earlier where there is something to say. Only for a
    /// receiver whose `Status` has `continuous`: an older version can't read
    /// this or the next one.
    Continuous {
        id: uuid::Uuid,
        project: ProjectId,
        /// As the asker has it: a push goes to the receiver.
        direction: crate::model::Direction,
        /// `Continuous::seen` of the answer before, 0 at first.
        seen: u64,
        /// For a pull, by which rules a file there counts.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ignore: Option<IgnoreSpec>,
        wait: u32,
    },
    /// The asker's continuous push or pull is over. Answered with `Ok`.
    EndContinuous {
        id: uuid::Uuid,
    },
    /// How the receiver arranges the commands of `projects`, those the
    /// asker has too. Answered with `CommandGroups`. Only for a receiver
    /// whose `Status` says it tells them: an older version can't read this.
    CommandGroups {
        projects: Vec<Held>,
    },
    /// Proposes new remote commands, or changes to ones the receiver runs
    /// for the asker, to the receiver's user, who accepts or rejects each
    /// (`proposals`). Answered with `Proposal`. Only for a receiver whose
    /// `Status` says it takes proposals, as are the two below: an older
    /// version can't read them.
    Propose {
        items: Vec<ProposedItem>,
        /// Those of the projects it moves rows in that the asker has too:
        /// a move finds any command there. An older version doesn't read
        /// this and finds only the ones it runs for the asker.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        held: Vec<Held>,
    },
    /// Where a proposal the asker made stands. Answered with
    /// `ProposalState`.
    ProposalState {
        id: ProposalId,
    },
    /// Takes back a proposal the asker made, if it still waits. Answered
    /// with `ProposalState`.
    WithdrawProposal {
        id: ProposalId,
    },
}

#[cfg(test)]
#[path = "protocol_tests.rs"]
mod tests;
