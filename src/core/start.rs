//! Bringing the core up: what the disk holds is loaded, the listeners
//! open, and the background tasks start.

use super::sightings::Sight;
use super::state::{StateHandle, UiState};
use super::{AppCore, Core, HostSearch, StartOptions, listen, peers, transfers, update};
use crate::backup::Finished;
use crate::identity::Identity;
use crate::net::Shared;
use crate::store::Store;
use anyhow::Context;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::{Notify, RwLock, mpsc};
use tracing::{error, info};

impl AppCore {
    pub fn start(store: Store, ctx: Option<egui::Context>) -> anyhow::Result<AppCore> {
        AppCore::start_with(store, ctx, StartOptions::default())
    }

    pub fn start_with(
        store: Store,
        ctx: Option<egui::Context>,
        opts: StartOptions,
    ) -> anyhow::Result<AppCore> {
        let restored = crate::backup::finish(&store)?;
        let mut settings = store.load_or_create_instance()?;
        let identity = Identity::load_or_create(&store.identity_dir())?;
        let peers = store.load_peers()?;
        let mut projects = store.load_projects()?;
        let mut library = store.load_shared_commands()?;
        let secrets = store.load_secrets()?;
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
        store.recovery.start(&runtime, settings.recovery);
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
        state.secrets = secrets.clone();
        state.selected_peer = settings
            .last_peer
            .filter(|id| peers.iter().any(|p| p.id == *id));
        state.peers = peers.iter().map(peers::offline_view).collect();
        state.ipv6 = ipv6;
        state.in_container = crate::address::in_container();
        let window = ctx.is_some();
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
            secrets: Arc::new(Mutex::new(secrets)),
            store: Arc::new(store),
            identity: Arc::new(identity),
            events,
            found: Default::default(),
            parked: Default::default(),
            pair_slot: Default::default(),
            writers: Default::default(),
            run_events: Default::default(),
            transfer_events: Default::default(),
            starts: Default::default(),
            continuous: crate::net::FromOthers::with(opts.pace.there()),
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
            aside: Default::default(),
            continuous: Arc::new(super::continuous::Desk::new(opts.pace)),
            runs: Default::default(),
            remote_calls: Default::default(),
            silences: Default::default(),
            control_port: opts.control,
            control: Default::default(),
            poll_now: Arc::new(Notify::new()),
            poll_problems: Arc::new(Mutex::new(HashMap::new())),
            viewer: Default::default(),
            opened: Default::default(),
            suggesting: Default::default(),
            updates,
            watcher: Default::default(),
            run_files: crate::run_files::Store::open(shared.store.root()),
            proposals: Arc::new(super::proposed::Desk::open(shared.store.root())),
            scratchpad_limits: Default::default(),
            shelf: crate::scratchpad::files::Shelf::open(shared.store.root()),
            note_sends: Default::default(),
            notes_sent: Default::default(),
            notification_limits: Default::default(),
            heard: Default::default(),
            speaker: Arc::new(if window {
                crate::sound::Speaker::real()
            } else {
                crate::sound::Speaker::silent()
            }),
            folders: Arc::new(super::file_manager::Shower::new(window)),
            program: opts.program.map(Arc::new),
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
        runtime.spawn(core.clone().proposals_start());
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
        let control = core.clone();
        runtime.spawn(async move { control.apply_control().await });

        match restored {
            Finished::Nothing => {}
            Finished::Restored(old) => ui.info(format!(
                "Restored all projects and commands. Previous configuration saved in {}.",
                old.display()
            )),
            Finished::Kept(why) => ui.error(format!("Nothing was restored. {why:#}")),
        }
        if moved && old_port != 0 {
            ui.warn(format!(
                "Port {old_port} was in use, so this computer now listens on port {port}. \
                 Paired computers find it again once discovery sees it."
            ));
        }
        core.name_those_to_pair_again();
        core.say_which_stopped();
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
}
