//! The bridge between the window and everything that touches the disk or the
//! network. The UI reads a snapshot (`state`) and sends requests (`act`);
//! the work itself runs on a tokio runtime this type owns, so the window
//! never waits for it.

mod actions;
mod alerts;
mod approval;
mod arrivals;
mod aside;
pub use approval::{Approval, Given, Supplied, SuppliedFile};
mod backup;
mod batch;
mod batch_run;
mod batch_state;
mod chain_built_in;
mod chain_command;
mod chain_compare;
mod chain_copy;
mod chain_library;
mod chain_names;
mod chain_pieces;
mod chain_run;
mod chain_save;
mod chain_steps;
mod chain_still;
mod commands;
mod commands_edit;
mod continuous;
mod control;
mod control_compare;
mod control_events;
mod control_groups;
mod control_groups_there;
mod control_list;
mod control_proposals;
mod control_pull;
mod control_pull_place;
mod control_pull_reply;
mod control_pull_words;
mod control_routes;
mod control_run;
mod control_transfer;
mod control_unattended;
mod details;
mod explain;
mod file_manager;
mod found;
mod handle;
mod history;
mod history_builtin;
mod history_files;
mod history_previews;
mod history_tracking;
pub use history::{History, Outcome, PastRun};
pub use history_files::{Kept, PREVIEWS, PastFile};
mod ignore_list;
mod input_types;
mod installing;
mod launch;
mod library;
mod listen;
mod net_events;
mod notifications;
mod options;
mod pair_again;
mod pair_time;
mod paired;
mod pairing;
mod peers;
mod poll;
mod program_run;
mod progress;
mod projects;
mod proposed;
mod proposed_apply;
mod proposed_chain;
mod proposed_decide;
mod proposed_grant;
mod proposed_send;
mod proposed_settings;
mod proposed_take;
mod pull_files;
mod quit;
mod reach;
mod recovery;
mod remote_allow;
mod remote_calls;
mod remote_chain;
mod remote_checks;
mod remote_host;
mod remote_offers;
mod remote_offers_pulls;
mod run_clock;
mod run_files_here;
mod run_here;
mod run_limits;
mod run_output;
mod run_state;
mod runs;
mod scratchpad;
mod scratchpad_api;
mod scratchpad_files;
mod scratchpad_receive;
mod scratchpad_send;
mod search;
mod secrets;
mod settings;
mod sightings;
mod start;
mod state;
mod stopped;
mod transfer_slot;
mod transfer_status;
mod transfer_words;
mod transfers;
mod update;
mod viewer;
mod watch;
mod watch_plan;
mod watch_round;

#[cfg(test)]
mod tests;

pub use actions::Action;
pub use arrivals::Arrival;
pub use batch_state::{Batch, BatchItem, BatchStep, ItemState, Underway};
pub use chain_save::ChainEdit;
pub use continuous::{ContinuousPace, OnNow, Ongoing};
pub use control::ControlPort;
pub use options::{HostSearch, StartOptions};
pub use pair_again::NEW_KEYS;
pub use projects::folder_problem;
pub use pull_files::FileGrant;
pub(crate) use pull_files::GrantKind;
pub use remote_calls::RemoteAsk;
pub use run_clock::RunClock;
pub use run_limits::Starts;
pub use run_output::RunOutput;
pub use scratchpad_files::Sending as NoteSending;
pub use state::{
    ACTIVITY_CAP, ActivityKind, ActivityLine, CommandRun, ControlState, HowOn, OUTPUT_CAP,
    OutgoingPairView, OutputLine, PairPromptView, PairState, PeerView, PromptState, RunStatus,
    TransferState, UiState,
};
pub use stopped::{Stopped, happened, placed};
pub use transfer_words::{left_unticked, name_list};
pub use update::{UpdateState, UpdateStep};
pub use watch::{Changes, Checked, Counts, every, how_often};

use crate::discovery::{Discovery, DiscoveryEvent};
use crate::model::InstanceId;
use crate::net::{NetEvent, Shared};
use sightings::{Sight, Source};
use state::StateHandle;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::{Notify, mpsc};
use tokio_util::sync::CancellationToken;

pub struct AppCore {
    runtime: Option<tokio::runtime::Runtime>,
    tx: mpsc::UnboundedSender<Msg>,
    core: Core,
    port: u16,
}

enum Msg {
    Act(Box<Action>),
    Settle(std::sync::mpsc::Sender<()>),
}

/// Everything the background tasks share. Cheap to clone.
#[derive(Clone)]
struct Core {
    shared: Shared,
    ui: StateHandle,
    discovery: Arc<Mutex<Option<Discovery>>>,
    incoming: Arc<Mutex<Option<pairing::Incoming>>>,
    outgoing: Arc<Mutex<Option<pairing::Outgoing>>>,
    transfer: Arc<Mutex<transfers::Slot>>,
    /// Transfers that have no place in the window take turns here.
    aside: Arc<aside::Aside>,
    continuous: Arc<continuous::Desk>,
    runs: runs::Runs,
    /// The runs under way on other computers.
    remote_calls: remote_calls::Calls,
    silences: remote_offers::Silences,
    /// Where the control API may answer, and the server while it does.
    control_port: ControlPort,
    control: Arc<tokio::sync::Mutex<Option<control::Serving>>>,
    poll_now: Arc<Notify>,
    /// Keeps `found` and the list in step with what each source sees.
    sight: Sight,
    /// The same, from tasks on the runtime, where `sight` mustn't wait.
    sightings: std::sync::mpsc::Sender<(Source, DiscoveryEvent)>,
    /// Whether the Computers dialog is open, so the host search looks often.
    looking: Arc<AtomicBool>,
    /// The dialog just opened: look now.
    look_now: Arc<Notify>,
    /// The last poll failure shown per peer, so it is said once.
    poll_problems: Arc<Mutex<HashMap<InstanceId, String>>>,
    /// The read behind the file viewer, stopped when the viewer goes.
    viewer: Arc<Mutex<Option<tokio::task::AbortHandle>>>,
    /// Counts files opened, so a late read of an earlier one is dropped.
    opened: Arc<std::sync::atomic::AtomicU64>,
    /// Counts the requests for suggested paths, likewise.
    suggesting: Arc<std::sync::atomic::AtomicU64>,
    /// None for a copy that doesn't update itself.
    updates: Option<Arc<update::Updater>>,
    /// What is asked of the checks for changes.
    watcher: Arc<watch::Watcher>,
    /// Where the files that go with runs here wait.
    run_files: Arc<crate::run_files::Store>,
    /// The files of notes that other computers sent.
    shelf: Arc<crate::scratchpad::files::Shelf>,
    /// What stops each note with files that the window is sending.
    note_sends: Arc<Mutex<HashMap<uuid::Uuid, CancellationToken>>>,
    /// The notes that programs here sent, the newest first.
    notes_sent: Arc<Mutex<Vec<scratchpad_send::SentNote>>>,
    proposals: Arc<proposed::Desk>,
    scratchpad_limits: Arc<Mutex<notifications::Limits>>,
    notification_limits: Arc<Mutex<notifications::Limits>>,
    /// What was heard lately of the requests that nothing else limits.
    heard: Arc<Mutex<alerts::Heard>>,
    speaker: Arc<crate::sound::Speaker>,
    /// What shows a folder, which is nothing for a copy without a window.
    folders: Arc<file_manager::Shower>,
    /// This app's own program, where it is known.
    program: Option<Arc<PathBuf>>,
}

/// A panic in one task must not wedge every other user of the lock.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl AppCore {
    /// The snapshot to draw. Hold the guard only while drawing.
    pub fn state(&self) -> MutexGuard<'_, UiState> {
        self.core.ui.lock()
    }

    /// Queues a request; never waits for it.
    pub fn act(&self, a: Action) {
        let _ = self.tx.send(Msg::Act(Box::new(a)));
    }

    /// Blocks until every action sent so far has been handled. Work an action
    /// starts in the background (a transfer, a pairing) may still be running.
    /// For tests and shutdown, not for the UI thread.
    pub fn settle(&self) {
        let (tx, rx) = std::sync::mpsc::channel();
        if self.tx.send(Msg::Settle(tx)).is_ok() {
            let _ = rx.recv();
        }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Whether the Computers dialog is open; the host search looks often
    /// while it is.
    pub fn looking(&self, open: bool) {
        let was = self.core.looking.swap(open, Ordering::Relaxed);
        if open && !was {
            self.core.look_now.notify_one();
        }
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.core.shared.store.logs_dir()
    }
}

impl Core {
    async fn run_actions(self, mut rx: mpsc::UnboundedReceiver<Msg>) {
        while let Some(msg) = rx.recv().await {
            match msg {
                Msg::Act(a) => {
                    if let Err(e) = self.handle(*a).await {
                        self.ui.error(format!("{e:#}"));
                    }
                }
                Msg::Settle(done) => {
                    let _ = done.send(());
                }
            }
        }
    }

    async fn net_events(self, mut rx: mpsc::UnboundedReceiver<NetEvent>) {
        while let Some(ev) = rx.recv().await {
            self.net_event(ev).await;
        }
    }
}
