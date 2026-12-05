//! The bridge between the window and everything that touches the disk or the
//! network. The UI reads a snapshot (`state`) and sends requests (`act`);
//! the work itself runs on a tokio runtime this type owns, so the window
//! never waits for it.

mod actions;
mod batch;
mod batch_run;
mod batch_state;
mod commands;
mod details;
mod found;
mod installing;
mod library;
mod listen;
mod options;
mod pairing;
mod peers;
mod poll;
mod progress;
mod projects;
mod reach;
mod runs;
mod search;
mod settings;
mod sightings;
mod state;
mod stopped;
mod transfer_slot;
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
pub use batch_state::{Batch, BatchItem, BatchStep, ItemState, Underway};
pub use options::{HostSearch, StartOptions};
pub use state::{
    ACTIVITY_CAP, ActivityKind, ActivityLine, CommandRun, OUTPUT_CAP, OutgoingPairView, OutputLine,
    PairPromptView, PairState, PeerView, PromptState, RunStatus, TransferState, UiState,
};
pub use stopped::{Stopped, happened, placed};
pub use transfer_words::{left_unticked, name_list};
pub use update::{UpdateState, UpdateStep};
pub use watch::{Changes, Checked, every, how_often};

use crate::commands::Running;
use crate::discovery::{Discovery, DiscoveryEvent};
use crate::identity::Identity;
use crate::model::{CommandId, InstanceId};
use crate::net::{NetEvent, Shared};
use crate::store::Store;
use anyhow::Context;
use sightings::{Sight, Source};
use state::StateHandle;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::{Notify, RwLock, mpsc};
use tracing::{error, info};

pub struct AppCore {
    runtime: Option<tokio::runtime::Runtime>,
    tx: mpsc::UnboundedSender<Msg>,
    core: Core,
    port: u16,
}

enum Msg {
    Act(Action),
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
    runs: Arc<Mutex<HashMap<CommandId, Running>>>,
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
    /// None for a copy that doesn't update itself.
    updates: Option<Arc<update::Updater>>,
    /// What is asked of the checks for changes.
    watcher: Arc<watch::Watcher>,
}

/// A panic in one task must not wedge every other user of the lock.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl AppCore {
    pub fn start(store: Store, ctx: Option<egui::Context>) -> anyhow::Result<AppCore> {
        AppCore::start_with(store, ctx, StartOptions::default())
    }

    pub fn start_with(
        store: Store,
        ctx: Option<egui::Context>,
        opts: StartOptions,
    ) -> anyhow::Result<AppCore> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let mut settings = store.load_or_create_instance()?;
        let identity = Identity::load_or_create(&store.identity_dir())?;
        let peers = store.load_peers()?;
        let mut projects = store.load_projects()?;
        let mut library = store.load_shared_commands()?;
        // A crash between saving the two files, or a lost one, leaves them
        // out of step; fix that before anything reads them.
        if crate::shared_commands::reconcile(&mut projects, &mut library) {
            store.save_shared_commands(&library)?;
            store.save_projects(&projects)?;
        }
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("project-transfer")
            .enable_all()
            .build()
            .context("could not start the background workers")?;
        let (listeners, moved) = {
            let _rt = runtime.enter();
            listen::listen(opts.bind_ip, settings.port, opts.preferred_port)?
        };
        let port = listeners[0].local_addr()?.port();
        let ipv6 = listeners
            .iter()
            .any(|l| l.local_addr().is_ok_and(|a| a.is_ipv6()));
        let old_port = settings.port;
        if settings.port != port {
            settings.port = port;
            store.save_instance(&settings)?;
        }

        let (events, net_rx) = mpsc::unbounded_channel();
        let mut state = UiState::new(settings.clone(), port);
        state.projects = projects.clone();
        state.shared_commands = library.clone();
        state.selected_peer = settings
            .last_peer
            .filter(|id| peers.iter().any(|p| p.id == *id));
        state.peers = peers.iter().map(peers::offline_view).collect();
        state.ipv6 = ipv6;
        state.in_container = crate::address::in_container();
        let ui = StateHandle::new(state, ctx);
        let updates = match opts.updates {
            crate::update::Updates::On(o) => Some(Arc::new(update::Updater::new(
                *o,
                store.root().to_path_buf(),
                store.logs_dir(),
            ))),
            crate::update::Updates::Off => None,
        };
        let shared = Shared {
            settings: Arc::new(RwLock::new(settings.clone())),
            peers: Arc::new(RwLock::new(peers)),
            projects: Arc::new(RwLock::new(projects)),
            shared_commands: Arc::new(RwLock::new(library)),
            store: Arc::new(store),
            identity: Arc::new(identity),
            events,
            found: Default::default(),
            parked: Default::default(),
            pair_slot: Default::default(),
            home: opts.home,
        };
        let sight = Sight::new(shared.found.clone(), ui.clone());
        let (sightings, seen) = std::sync::mpsc::channel();
        let on_thread = sight.clone();
        // Ends once every sender is gone with the core.
        std::thread::Builder::new()
            .name("sightings".into())
            .spawn(move || {
                while let Ok((source, ev)) = seen.recv() {
                    on_thread.apply(source, ev);
                }
            })
            .context("could not start the background workers")?;
        let core = Core {
            shared: shared.clone(),
            ui: ui.clone(),
            sight,
            sightings,
            looking: Default::default(),
            look_now: Default::default(),
            discovery: Arc::new(Mutex::new(None)),
            incoming: Arc::new(Mutex::new(None)),
            outgoing: Arc::new(Mutex::new(None)),
            transfer: Arc::new(Mutex::new(transfers::Slot::default())),
            runs: Arc::new(Mutex::new(HashMap::new())),
            poll_now: Arc::new(Notify::new()),
            poll_problems: Arc::new(Mutex::new(HashMap::new())),
            viewer: Default::default(),
            opened: Default::default(),
            updates,
            watcher: Default::default(),
        };

        for listener in listeners {
            let (shared, server_ui) = (shared.clone(), ui.clone());
            runtime.spawn(async move {
                if let Err(e) = crate::net::serve(shared, listener).await {
                    error!("the server stopped: {e:#}");
                    server_ui.error(format!(
                        "This computer stopped accepting connections ({e:#}). Restart Project \
                     Transfer."
                    ));
                }
            });
        }
        runtime.spawn(core.clone().net_events(net_rx));
        runtime.spawn(core.clone().poll_loop());
        runtime.spawn(core.clone().watch_loop());
        if opts.hosts != HostSearch::Off {
            runtime.spawn(core.clone().search(opts.hosts));
        }
        if ui.lock().selected_peer.is_some() {
            // The restored peer's dot should not wait for the first tick.
            core.poll_now.notify_one();
        }
        let (tx, rx) = mpsc::unbounded_channel();
        runtime.spawn(core.clone().run_actions(rx));
        runtime.spawn(core.clone().start_updates());

        if moved && old_port != 0 {
            ui.warn(format!(
                "Port {old_port} was in use, so this computer now listens on port {port}. \
                 Paired computers find it again once discovery sees it."
            ));
        }
        info!("{} listening on port {port}", settings.name);
        if opts.discovery {
            core.start_discovery(&settings.name, settings.id, port, ipv6);
        }
        Ok(AppCore {
            runtime: Some(runtime),
            tx,
            core,
            port,
        })
    }

    /// The snapshot to draw. Hold the guard only while drawing.
    pub fn state(&self) -> MutexGuard<'_, UiState> {
        self.core.ui.lock()
    }

    /// Queues a request; never waits for it.
    pub fn act(&self, a: Action) {
        let _ = self.tx.send(Msg::Act(a));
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

impl Drop for AppCore {
    fn drop(&mut self) {
        if let Some(d) = lock(&self.core.discovery).take() {
            d.stop();
        }
        for (_, r) in lock(&self.core.runs).drain() {
            r.stop();
        }
        if let Some(rt) = self.runtime.take() {
            rt.shutdown_background();
        }
    }
}

impl Core {
    async fn run_actions(self, mut rx: mpsc::UnboundedReceiver<Msg>) {
        while let Some(msg) = rx.recv().await {
            match msg {
                Msg::Act(a) => {
                    if let Err(e) = self.handle(a).await {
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
