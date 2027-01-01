//! What an instance answers a request with.

use super::{FolderScan, ProjectSummary, Reachable, RemoteCommand, RemoteProject, StepRun};
use crate::model::{Command, InstanceId, Permissions, SharedCommand};
use crate::proposals::{Answer, Heard, Layouts};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum Response {
    Hello {
        id: InstanceId,
        name: String,
        version: u32,
    },
    /// The responder's nonce, in hex, sent as soon as the commitment arrives.
    PairNonce {
        nonce: String,
    },
    /// `granted` is what the responder allows the requester.
    PairResult {
        accepted: bool,
        granted: Permissions,
    },
    Status {
        allows: Permissions,
        projects: Vec<ProjectSummary>,
        /// The answering computer's other paired computers that it sees on
        /// the network right now, and so can pass a connection along to.
        #[serde(default)]
        reachable: Vec<Reachable>,
        /// The commands the answering computer runs for the asker. None
        /// from a version that runs none for anyone, which must not be
        /// sent `RunRemote`.
        #[serde(default)]
        remote_commands: Option<Vec<RemoteCommand>>,
        /// Whether the answering computer knows proposed commands. False
        /// from an older version, which must not be sent `Propose`,
        /// `ProposalState` or `WithdrawProposal`.
        #[serde(default)]
        proposals: bool,
        #[serde(default)]
        notifications: bool,
        #[serde(default)]
        scratchpad: bool,
        #[serde(default)]
        run_events: bool,
        /// Whether the answering computer knows `CommandGroups`, and finds
        /// any command a proposal moves in a project both have.
        #[serde(default)]
        command_groups: bool,
        /// Whether it takes `ScratchpadFiles`.
        #[serde(default)]
        scratchpad_files: bool,
        /// Whether that may replace a note the asker sent.
        #[serde(default)]
        scratchpad_replace: bool,
        /// Whether it knows `ProposedItem::options` and proposed ignore
        /// rules.
        #[serde(default)]
        proposal_options: bool,
        /// Whether it knows `ProposedItem::reason` and `Environment`.
        #[serde(default)]
        proposal_reasons: bool,
        #[serde(default)]
        proposal_projects: bool,
        /// How its user likes proposed commands to be made, in their own
        /// words. Empty also while they take no proposals.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        proposal_preferences: String,
        /// Whether it sends any part of a file (`ReadFile::from`) and a
        /// still of one (`ReadStill`).
        #[serde(default)]
        pictures: bool,
        /// Whether it knows `Continuous`, and what a pass is.
        #[serde(default)]
        continuous: bool,
    },
    Compared(crate::transfer::inventory::Inventory),
    TransferStatus(Option<crate::model::Direction>),
    RunEvents {
        cursor: uuid::Uuid,
        missed: bool,
        events: Vec<crate::net::Completion>,
    },
    /// Where a continuous push or pull stands on the answering computer.
    Continuous {
        /// For a pull, counts up as files change there. No more than that
        /// is told of them.
        seen: u64,
        /// Its user there stopped it.
        stopped: bool,
        /// The app there is closing.
        #[serde(default)]
        closing: bool,
        /// For a pull: its system doesn't tell it of changes, so it looks
        /// for them every so often.
        #[serde(default)]
        slow: bool,
    },
    ProjectInfo(Option<RemoteProject>),
    Manifest(Box<FolderScan>),
    Hashes(HashMap<String, String>),
    /// How many files each folder `CountFiles` asked about holds, by path.
    FileCounts(HashMap<String, u64>),
    FileHeader {
        size: u64,
        mtime_ms: i64,
        exec: bool,
    },
    /// A part of a file: `size` is the whole file's, and `len` of its bytes
    /// follow.
    FilePart {
        size: u64,
        mtime_ms: i64,
        len: u64,
    },
    /// A picture made of a file: a PNG of `len` bytes, at most `MAX_PART`,
    /// follows. None could be made if that is 0.
    Still {
        /// As wide and high as the file has the picture, where the
        /// computer that made it can tell.
        sides: Option<[u32; 2]>,
        /// The file ends before the picture in it does.
        cut_short: bool,
        len: u64,
    },
    /// The merged list, without `last_run_hash`.
    Commands(Vec<Command>),
    /// `Commands` with every shared command the answering computer has
    /// after the merge, for an asker that sent its own.
    CommandsWithShared {
        commands: Vec<Command>,
        shared: Vec<SharedCommand>,
    },
    /// Send the files `RunRemote` or `ScratchpadFiles` announced: they fit, and there is room
    /// for them.
    TakeFiles,
    /// The command `RunRemote` asked for started. Until then it may wait
    /// for an earlier run of it to end.
    RemoteStarted,
    /// One line a command run by `RunRemote` printed, or a piece of one
    /// too long to send whole. `open` when no line end followed the text.
    RemoteLine {
        stderr: bool,
        text: String,
        open: bool,
        /// On the line that says how a step of a chain went. Missing from
        /// a version that didn't time them.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step: Option<StepRun>,
    },
    /// What a chain run by `RunRemote` is at now, for as long as that
    /// lasts: the step it runs, and which time that is.
    RemoteAt {
        at: String,
        /// How long the chain has run by then, without what it waited for:
        /// its turn, someone's approval, its files. Missing from a version
        /// that didn't time runs, as in `RemoteExit`.
        #[serde(default)]
        ran_ms: Option<u64>,
        /// It waits for one of those now, so that time stands still until
        /// the next of these.
        #[serde(default)]
        still: bool,
    },
    /// That command ended. `code` is None when something stopped it.
    RemoteExit {
        code: Option<i32>,
        #[serde(default)]
        duration_ms: Option<u64>,
    },
    CommandGroups(Layouts),
    /// What became of `Propose`.
    Proposal(Answer),
    Notification(crate::notifications::Delivery),
    Scratchpad(crate::scratchpad::Delivery),
    /// Where a proposal stands: None when the answering computer knows of
    /// no such proposal from the asker, or forgot it a day after it was
    /// decided.
    ProposalState(Option<Heard>),
    Ok,
    /// `Ok` to a `PutFile` or `SetMtime` where the disk has the file by
    /// another time than it was sent with: one with FAT can't hold every one.
    /// Only for a push that asks for it (`BeginPush::own_times`).
    OwnTime {
        size: u64,
        mtime_ms: i64,
    },
    Refused {
        reason: String,
    },
}
