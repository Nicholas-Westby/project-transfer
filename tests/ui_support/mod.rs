//! Harnesses and seeded states for the UI tests and screenshots.

#![allow(dead_code)]

pub mod a11y;
pub mod batch;
pub mod built_in;
pub mod chain_tasks;
pub mod chains;
pub mod compact;
pub mod continuous;
pub mod drawn;
pub mod drive;
pub mod edges;
pub mod elsewhere;
pub mod lint;
pub mod list;
pub mod lit;
pub mod nested;
pub mod notes;
pub mod parts;
pub mod pictures;
pub mod pixels;
pub mod preview;
pub mod proposals;
pub mod proposed;
pub mod recovery;
pub mod remote;
pub mod run_files;
pub mod secrets;
pub mod seed;
pub mod shots;
pub mod tours;
pub mod typed;
pub mod viewer;

use seed::seeded_state;
pub use seed::{sample_preview, with_pair_prompt};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Action, AppCore, HostSearch, StartOptions, TransferState, UiState};
use project_transfer::discovery::Discovered;
use project_transfer::manifest::{Change, Entry, Kind};
use project_transfer::protocol::PROTOCOL_VERSION;
use project_transfer::store::Store;
use project_transfer::ui::project_order::sorted;
use project_transfer::ui::{App, Backend, FolderPicker};
use project_transfer::update::Updates;
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const SIZE: [f32; 2] = [1100.0, 720.0];
/// The smallest window `main` allows.
pub const SMALLEST: [f32; 2] = [900.0, 600.0];
/// Tests click by position, so everything they touch must be on screen.
pub const TEST_SIZE: [f32; 2] = [1300.0, 1100.0];

/// Never opens a window; tests that need a folder set one first.
#[derive(Default)]
pub struct NoPicker;

impl FolderPicker for NoPicker {
    fn pick_folder(&self, _title: &str) -> Option<PathBuf> {
        None
    }

    fn pick_files(&self, _title: &str, _many: bool) -> Vec<PathBuf> {
        Vec::new()
    }
}

pub fn harness(backend: Arc<dyn Backend>) -> Harness<'static, App> {
    build(backend, Box::new(NoPicker), TEST_SIZE, 1.0, false)
}

/// The app as eframe runs it, so panels fill the whole window.
pub fn build(
    backend: Arc<dyn Backend>,
    picker: Box<dyn FolderPicker>,
    size: [f32; 2],
    ppp: f32,
    wgpu: bool,
) -> Harness<'static, App> {
    let mut b = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(ppp);
    let mut kept = None;
    if wgpu {
        // The renderer is set up at once, not at the first frame.
        pixels::one_at_a_time();
        let (renderer, state) = parts::renderer();
        b = b.renderer(renderer);
        kept = Some(state);
    }
    let mut h = b.build_eframe(move |_cc| on_first(backend, picker));
    if let Some(state) = kept {
        parts::keep(&h, state);
    }
    // The first frame only loads fonts, and sheets settle their size over
    // a few more; clicks go by position, so let the layout come to rest.
    h.run_steps(6);
    h
}

/// The app on the first project of its list. The app itself opens on Home,
/// but most tests are about a project's page; `home` goes back.
pub fn on_first(backend: Arc<dyn Backend>, picker: Box<dyn FolderPicker>) -> App {
    let first = first_listed(&backend.snapshot());
    let mut app = App::new(backend, picker);
    app.view.selected = first;
    app
}

fn first_listed(s: &UiState) -> Option<project_transfer::model::ProjectId> {
    let mut listed = sorted(&s.projects, s.me.project_sort, &s.me.project_order);
    listed.retain(|p| s.me.project_groups.lists(p.id));
    listed.first().map(|p| p.id)
}

/// Shows the first project the core has by now.
pub fn show_first(core: &AppCore, h: &mut Harness<'static, App>) {
    h.state_mut().view.selected = first_listed(&core.state());
    h.run();
}

/// Shows Home, where the app itself opens.
pub fn home(h: &mut Harness<'static, App>) {
    h.state_mut().view.selected = None;
    h.run_steps(4);
}

pub fn live(dir: &Path) -> (Arc<AppCore>, Harness<'static, App>) {
    let opts = StartOptions {
        discovery: false,
        bind_ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
        preferred_port: 0,
        home: Some(dir.join("user")),
        hosts: HostSearch::Off,
        updates: Updates::Off,
        control: project_transfer::core::ControlPort::Never,
        program: None,
        pace: Default::default(),
    };
    let core = Arc::new(
        AppCore::start_with(Store::open_at(dir.join("home")).unwrap(), None, opts).unwrap(),
    );
    core.act(Action::SetProjectsFolder(dir.join("Dev")));
    core.settle();
    let h = harness(core.clone());
    (core, h)
}

pub fn ui_harness(fake: Arc<FakeBackend>) -> Harness<'static, App> {
    harness(fake)
}

/// Opens the sample preview with three drawings changed in its first
/// folder: two in the top `exports` folder and one deeper, so the ignore
/// dialog has folders to offer.
pub fn with_drawings(s: &mut UiState) {
    let mut p = sample_preview(s);
    for rel in [
        "exports/2026/plot-01.svg",
        "exports/2026/plot-02.svg",
        "src/exports/beds.svg",
    ] {
        p.folders[0].plan.changes.push(changed(rel));
    }
    s.transfer = TransferState::Ready(p);
}

/// Opens the sample preview with nothing left to do, as when a comparison
/// finds both copies the same.
pub fn nothing_to_do(s: &mut UiState) {
    let mut p = sample_preview(s);
    for f in &mut p.folders {
        f.plan.changes.clear();
    }
    s.transfer = TransferState::Ready(p);
}

/// A file a preview rewrites.
pub fn changed(rel: &str) -> Change {
    let kind = Kind::File {
        size: 2_400,
        mtime_ms: 0,
        exec: false,
    };
    let entry = Entry {
        rel: rel.into(),
        kind,
    };
    Change::Update {
        entry,
        dest_newer: false,
    }
}

/// Adds a computer listed through Desktop Swift Heron, which Laptop Quiet
/// Finch is reached through too.
pub fn with_relay(s: &mut UiState) {
    let desktop = s.peers[0].peer.id;
    s.discovered.push(Discovered {
        id: uuid::Uuid::from_u128(5),
        name: "Tower Calm Wren".into(),
        addrs: vec![],
        version: PROTOCOL_VERSION,
        via: Some(desktop),
    });
    s.peers[1].peer.via = Some(desktop);
}

/// Desktop Swift Heron's pairing is from before computers had their present
/// keys, so it has to be paired again. It runs a command here.
pub fn with_older_pairing(s: &mut UiState) {
    let p = &mut s.peers[0];
    p.peer.fingerprint = "ab".repeat(32);
    p.peer.last_address = Some("192.168.1.30:47820".parse().unwrap());
    p.online = false;
    p.last_seen_ms = None;
    s.remote_projects.clear();
    remote::kept_for(s, &[remote::DESKTOP]);
}

/// And it asks to.
pub fn with_pair_again_prompt(s: &mut UiState) {
    with_older_pairing(s);
    with_pair_prompt(s);
    let prompt = s.pair_prompt.as_mut().unwrap();
    prompt.from_id = remote::DESKTOP;
    prompt.from_name = "Desktop Swift Heron".into();
}

pub fn open_computers(h: &mut Harness<'static, App>) {
    h.get_by_role(egui::accesskit::Role::ComboBox).click();
    h.run();
    h.get_by_label("Manage paired computers…").click();
    // With nobody new on the network a spinner keeps it from coming to rest.
    h.run_ok();
}

/// A state the test sets directly, recording the actions the UI sends.
pub struct FakeBackend {
    state: Mutex<UiState>,
    acts: Mutex<Vec<Action>>,
}

impl Backend for FakeBackend {
    fn snapshot(&self) -> UiState {
        self.state.lock().unwrap().clone()
    }

    fn act(&self, a: Action) {
        self.acts.lock().unwrap().push(a);
    }
}

impl FakeBackend {
    pub fn seeded() -> Arc<FakeBackend> {
        Arc::new(FakeBackend {
            state: Mutex::new(seeded_state()),
            acts: Mutex::new(Vec::new()),
        })
    }

    pub fn empty() -> Arc<FakeBackend> {
        let mut s = seeded_state();
        s.projects.clear();
        s.peers.clear();
        s.selected_peer = None;
        s.remote_projects.clear();
        s.command_runs.clear();
        s.activity.truncate(1);
        Arc::new(FakeBackend {
            state: Mutex::new(s),
            acts: Mutex::new(Vec::new()),
        })
    }

    pub fn update(&self, f: impl FnOnce(&mut UiState)) {
        f(&mut self.state.lock().unwrap());
    }

    pub fn actions(&self) -> Vec<Action> {
        self.acts.lock().unwrap().clone()
    }
}

/// The buttons whose names start with `verb` and a space, such as every
/// row's "Edit <command>", in the order they are made.
#[allow(dead_code)] // Not every test binary uses it.
pub fn buttons<'h>(
    h: &'h Harness<'static, App>,
    verb: &'h str,
) -> impl Iterator<Item = egui_kittest::Node<'h>> + 'h {
    use egui_kittest::kittest::by;
    let said = move |n: &egui_kittest::kittest::AccessKitNode<'_>| {
        n.role() == egui::accesskit::Role::Button
            && n.label()
                .is_some_and(|l| l.starts_with(&format!("{verb} ")))
    };
    h.query_all(by().predicate(said))
}
