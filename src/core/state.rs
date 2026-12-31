//! The snapshot the UI draws each frame, and the handle that changes it.

pub use super::run_state::{CommandRun, HowOn, OUTPUT_CAP, OutputLine, RunStatus};
use crate::discovery::Discovered;
use crate::model::{
    CommandId, InstanceId, InstanceSettings, Peer, Permissions, Project, ProjectId, SharedCommand,
};
use crate::protocol::{RemoteCommand, RemoteProject};
use crate::secrets::Secret;
use crate::transfer::{Preview, Summary, TransferRequest};
use crate::viewer::FileView;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The activity strip shows recent lines; older ones live in the log file.
pub const ACTIVITY_CAP: usize = 500;

#[derive(Clone, Debug)]
pub struct UiState {
    pub me: InstanceSettings,
    pub restore_on_restart: bool,
    /// The port this instance listens on, for "Add by address" on another computer.
    pub port: u16,
    pub peers: Vec<PeerView>,
    pub discovered: Vec<Discovered>,
    pub projects: Vec<Project>,
    /// Deleted ones too, marked, as they are kept until every computer
    /// has heard.
    pub shared_commands: Vec<SharedCommand>,
    pub secrets: Vec<Secret>,
    pub selected_peer: Option<InstanceId>,
    pub activity: Vec<ActivityLine>,
    /// Another computer asks to pair; answer with `Action::AnswerPair`.
    pub pair_prompt: Option<PairPromptView>,
    /// A pairing this computer started.
    pub pairing: Option<OutgoingPairView>,
    /// Why the last "Add by address" failed, for an inline error.
    pub address_error: Option<String>,
    pub transfer: TransferState,
    /// The pull `transfer` is about, while it is one a program on this
    /// computer asked for through the control API and nobody here did.
    pub by_program: Option<TransferRequest>,
    /// The selected peer's projects, as of its last status answer.
    pub remote_projects: HashMap<ProjectId, RemoteProject>,
    pub approvals: Vec<Arc<super::Approval>>,
    /// What the open sheet shows of the files that go with a run.
    pub previews: crate::run_files::Previews,
    pub(super) decisions: HashMap<uuid::Uuid, tokio::sync::watch::Sender<bool>>,
    pub history: super::History,
    pub recovery: Option<Arc<crate::recovery::Listing>>,
    pub recovery_note: Option<Result<String, String>>,
    pub recovery_busy: bool,
    pub suggestions: Option<(uuid::Uuid, Arc<[String]>)>,
    pub(super) checking_path: Option<uuid::Uuid>,
    pub explanation: Option<(
        uuid::Uuid,
        Result<crate::ignore_rules::explain::Answer, String>,
    )>,
    pub command_runs: HashMap<CommandId, CommandRun>,
    /// The commands each paired computer runs for this one, as it last
    /// said. The selected computer's are kept fresh; the others' are from
    /// the last time something asked for them all.
    pub remote_commands: HashMap<InstanceId, Vec<RemoteCommand>>,
    /// Runs this computer asked for, by host, project there and command.
    pub remote_runs: HashMap<(InstanceId, ProjectId, CommandId), CommandRun>,
    /// The file the viewer over the preview shows, if any.
    pub file_view: Option<FileView>,
    /// Whether this computer listens on IPv6 too, so its IPv6 addresses
    /// can be given out.
    pub ipv6: bool,
    /// Whether this copy runs in a container, whose addresses mean nothing
    /// outside it.
    pub in_container: bool,
    pub update: super::UpdateState,
    /// What the checks for changes found in the starred projects.
    pub changes: super::Changes,
    /// Whether other programs on this computer can reach the control API.
    pub control: ControlState,
    /// What paired computers proposed that waits for this computer's user, oldest first.
    pub proposals: Vec<crate::proposals::Received>,
    /// Share the inbox across frames. Only arrivals and dismissals change it.
    pub notifications: Arc<Vec<crate::notifications::Received>>,
    pub scratchpad: Arc<Vec<crate::scratchpad::Entry>>,
    pub scratch_result: Option<(uuid::Uuid, Result<crate::scratchpad::Done, String>)>,
    /// How far a note's files are that the window sends.
    pub note_sending: Option<super::NoteSending>,
    /// Transfers that brought files here since the app started, newest first.
    pub arrivals: Vec<super::Arrival>,
    /// The continuous pushes and pulls that are on, other computers' too, in
    /// the order they began.
    pub continuous: Vec<super::Ongoing>,
    /// How the last few that waited stopped waiting (`proposals::ended`).
    pub proposals_ended: Vec<crate::proposals::ended::Ended>,
}

/// The control API as it is right now.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum ControlState {
    /// Turned off in Settings, or not started yet.
    #[default]
    Off,
    On {
        /// Where it answers, such as `http://127.0.0.1:47821`.
        url: String,
        /// The file other programs read the address and the token from.
        file: PathBuf,
    },
    /// Why it could not start.
    Failed(String),
}

impl UiState {
    pub fn new(me: InstanceSettings, port: u16) -> UiState {
        UiState {
            me,
            port,
            peers: Vec::new(),
            discovered: Vec::new(),
            projects: Vec::new(),
            shared_commands: Vec::new(),
            secrets: Vec::new(),
            selected_peer: None,
            activity: Vec::new(),
            pair_prompt: None,
            pairing: None,
            address_error: None,
            restore_on_restart: false,
            transfer: TransferState::Idle,
            by_program: None,
            remote_projects: HashMap::new(),
            approvals: Vec::new(),
            previews: Default::default(),
            decisions: HashMap::new(),
            history: Default::default(),
            recovery: None,
            recovery_note: None,
            recovery_busy: false,
            checking_path: None,
            suggestions: None,
            explanation: None,
            command_runs: HashMap::new(),
            remote_commands: HashMap::new(),
            remote_runs: HashMap::new(),
            file_view: None,
            ipv6: false,
            in_container: false,
            update: super::UpdateState::Off,
            changes: Default::default(),
            control: ControlState::Off,
            proposals: Vec::new(),
            notifications: Default::default(),
            scratchpad: Default::default(),
            note_sending: None,
            scratch_result: None,
            arrivals: Vec::new(),
            continuous: Vec::new(),
            proposals_ended: Vec::new(),
        }
    }

    pub fn peer(&self, id: InstanceId) -> Option<&PeerView> {
        self.peers.iter().find(|p| p.peer.id == id)
    }

    pub fn project(&self, id: ProjectId) -> Option<&Project> {
        self.projects.iter().find(|p| p.id == id)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PeerView {
    pub peer: Peer,
    /// Answered the last status request.
    pub online: bool,
    /// Where it answered, or where it was last reached.
    pub address: Option<SocketAddr>,
    pub last_seen_ms: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum TransferState {
    #[default]
    Idle,
    Preparing,
    Ready(Preview),
    /// `done` and `total` are bytes of file content; `files` is how many
    /// files and links the transfer writes.
    Running {
        done: u64,
        total: u64,
        files: u64,
        current: String,
        /// When it began, for the elapsed time.
        started: Instant,
        /// The estimate of the time still needed, once there is one.
        left: Option<Duration>,
    },
    Finished(Summary),
    Failed(super::Stopped),
    /// Several projects at once, from comparing them to the results.
    Batch(super::Batch),
}

impl TransferState {
    /// Comparing or copying, when nothing else may start.
    pub fn busy(&self) -> bool {
        match self {
            TransferState::Preparing | TransferState::Running { .. } => true,
            TransferState::Batch(b) => b.busy(),
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivityKind {
    Info,
    Warn,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActivityLine {
    pub at_ms: i64,
    pub text: String,
    pub kind: ActivityKind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PairPromptView {
    pub from_id: InstanceId,
    pub from_name: String,
    pub code: String,
    /// What the other computer asks this one to allow it.
    pub requested: Permissions,
    /// What the other computer allows this one.
    pub offered: Permissions,
    pub state: PromptState,
    /// When the request goes unanswered, in ms since the epoch.
    pub answer_by_ms: Option<i64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PromptState {
    /// Waiting for this computer's user to accept or decline.
    Asking,
    /// Accepted here; waiting for the other computer's user to confirm the code.
    Waiting,
    Done,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct OutgoingPairView {
    pub target_name: String,
    /// Shown once the connection is up, so both screens can be compared.
    pub code: Option<String>,
    pub state: PairState,
    /// Someone on the other computer accepted.
    pub other_accepted: bool,
    /// When the code check here goes unanswered, in ms since the epoch.
    pub answer_by_ms: Option<i64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PairState {
    Connecting,
    /// The code is shown; this computer's user says whether it matches.
    Confirm,
    /// Confirmed here; waiting for someone to accept on the other computer.
    Waiting,
    Done,
    Failed(String),
}

/// Shared by the UI thread and the background tasks. Every change goes
/// through `update`, which asks egui to draw again.
#[derive(Clone)]
pub(crate) struct StateHandle {
    inner: Arc<Mutex<UiState>>,
    ctx: Option<egui::Context>,
}

impl StateHandle {
    pub(crate) fn new(state: UiState, ctx: Option<egui::Context>) -> StateHandle {
        StateHandle {
            inner: Arc::new(Mutex::new(state)),
            ctx,
        }
    }

    /// A panic elsewhere must not take the window down with it.
    pub(crate) fn lock(&self) -> MutexGuard<'_, UiState> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(crate) fn update<T>(&self, f: impl FnOnce(&mut UiState) -> T) -> T {
        let out = f(&mut self.lock());
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
        out
    }

    /// Whether its user looks elsewhere: the window is behind another one,
    /// minimized or covered, or there is none. One that is hidden draws
    /// nothing and keeps the input of its last frame, so that this goes by
    /// what the system said since.
    pub(crate) fn away(&self) -> bool {
        self.ctx.as_ref().is_none_or(|ctx| {
            ctx.input(|i| {
                let window = i.viewport();
                let hidden = [window.minimized, window.occluded];
                !i.raw.focused || hidden.contains(&Some(true))
            })
        })
    }

    /// Ask the window manager once on arrival, even for a minimized
    /// window that isn't drawing. Never bring it to the front.
    pub(crate) fn attention_if_away(&self) {
        if let Some(ctx) = &self.ctx
            && self.away()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                egui::UserAttentionType::Informational,
            ));
        }
    }

    pub(crate) fn info(&self, text: impl Into<String>) {
        self.activity(ActivityKind::Info, text.into());
    }

    pub(crate) fn warn(&self, text: impl Into<String>) {
        self.activity(ActivityKind::Warn, text.into());
    }

    pub(crate) fn error(&self, text: impl Into<String>) {
        self.activity(ActivityKind::Error, text.into());
    }

    fn activity(&self, kind: ActivityKind, text: String) {
        let line = ActivityLine {
            at_ms: crate::transfer::projects::now_ms(),
            text,
            kind,
        };
        let repeat = self.update(|s| {
            // A peer that keeps failing would otherwise fill the strip.
            if let Some(last) = s.activity.last_mut()
                && last.text == line.text
                && last.kind == line.kind
            {
                last.at_ms = line.at_ms;
                return true;
            }
            s.activity.push(line.clone());
            if s.activity.len() > ACTIVITY_CAP {
                let extra = s.activity.len() - ACTIVITY_CAP;
                s.activity.drain(..extra);
            }
            false
        });
        // ...and the log, which has no line to fold a repeat into.
        if !repeat {
            match kind {
                ActivityKind::Info => tracing::info!("{}", line.text),
                ActivityKind::Warn => tracing::warn!("{}", line.text),
                ActivityKind::Error => tracing::error!("{}", line.text),
            }
        }
    }
}
