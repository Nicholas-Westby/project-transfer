//! Renders each screen and dialog to PNG files for a person to look at.

mod approvals;
mod batch;
mod between;
mod chain_tasks;
mod chains;
mod chains_elsewhere;
mod commands;
mod compact;
mod compare;
mod continuous;
mod environment;
mod file_grants;
mod files;
mod groups;
mod help_search;
mod history;
pub mod home;
mod ignores;
mod inputs;
mod menus;
mod note_versions;
mod notifications;
mod organize;
pub mod page_viewer;
mod pairing;
mod pictures;
mod preview;
mod proposals;
mod proposed;
mod pull;
mod remote;
mod required;
mod scratchpad;
mod secrets;
mod settings;
mod small;
mod suggestions;
mod themes;
mod tours;
mod types;
mod update;
mod viewer;

use super::{FakeBackend, SIZE, sample_preview};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Action, TransferState};
use project_transfer::model::ThemeChoice;
use project_transfer::net::Place;
use project_transfer::transfer::{Failure, Summary};
use project_transfer::ui::{App, FolderPicker};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct FixedPicker;

impl FolderPicker for FixedPicker {
    fn pick_folder(&self, _title: &str) -> Option<PathBuf> {
        Some(PathBuf::from("/Users/jdoe/Dev/seed-catalog"))
    }

    fn pick_files(&self, _title: &str, _many: bool) -> Vec<PathBuf> {
        files::picked()
    }
}

fn shot(
    dir: &Path,
    name: &str,
    fake: Arc<FakeBackend>,
    setup: impl FnOnce(&mut Harness<'static, App>),
) {
    shot_at(dir, name, fake, SIZE, setup);
}

/// `shot` in a window `size` points large.
fn shot_at(
    dir: &Path,
    name: &str,
    fake: Arc<FakeBackend>,
    size: [f32; 2],
    setup: impl FnOnce(&mut Harness<'static, App>),
) {
    if skipped(name) {
        return;
    }
    let mut h = window(fake, size);
    h.run_ok();
    setup(&mut h);
    h.run_ok();
    finish(dir, name, &mut h);
}

/// What a check looks at every screen for, and what it found so far.
struct Check {
    look: fn(&Harness<'static, App>, &str) -> Vec<String>,
    /// Shows every screen in this theme and at this density instead of its own.
    at: Option<(ThemeChoice, f32)>,
    found: Vec<String>,
}

thread_local! {
    /// None while drawing.
    static CHECK: RefCell<Option<Check>> = const { RefCell::new(None) };
}

fn linting() -> bool {
    CHECK.with(|c| c.borrow().is_some())
}

/// `UI_SHOTS_ONLY=17` renders only the shots whose names start so. The
/// lint looks at every one.
fn skipped(name: &str) -> bool {
    !linting() && std::env::var("UI_SHOTS_ONLY").is_ok_and(|only| !name.starts_with(&only))
}

/// Lays every screen out, undrawn, and returns what `lint::faults` finds
/// in each one's tree.
pub fn lint_all() -> Vec<String> {
    check_all(None, super::lint::faults)
}

/// Lays every screen out, undrawn, and returns what `look` finds in each:
/// `at` a theme and a number of pixels per point, or as each screen is.
pub fn check_all(
    at: Option<(ThemeChoice, f32)>,
    look: fn(&Harness<'static, App>, &str) -> Vec<String>,
) -> Vec<String> {
    let found = Vec::new();
    CHECK.with(|c| *c.borrow_mut() = Some(Check { look, at, found }));
    all(Path::new("unused"));
    let done = CHECK.with(|c| c.borrow_mut().take());
    done.map(|c| c.found).unwrap_or_default()
}

/// A window for a screen, drawn only when pictures are wanted.
fn window(fake: Arc<FakeBackend>, size: [f32; 2]) -> Harness<'static, App> {
    window_at(fake, size, 2.0)
}

/// `window` at `ppp` pixels per point.
fn window_at(fake: Arc<FakeBackend>, size: [f32; 2], ppp: f32) -> Harness<'static, App> {
    let at = CHECK.with(|c| c.borrow().as_ref().and_then(|c| c.at));
    if let Ok(tag) = std::env::var("UI_SHOTS_THEME") {
        let mut all = super::pixels::themes();
        let (_, theme) = all.find(|(t, _)| *t == tag).expect("a theme's tag");
        fake.update(|s| s.me.theme = theme);
    }
    if let Some((theme, _)) = at {
        fake.update(|s| s.me.theme = theme);
    }
    let ppp = at.map_or(ppp, |(_, ppp)| ppp);
    super::build(fake, Box::new(FixedPicker), size, ppp, !linting())
}

/// Saves the picture of the screen `name`, or checks its tree. It asks
/// about the name too, as some screens are laid out without asking.
fn finish(dir: &Path, name: &str, h: &mut Harness<'static, App>) {
    if let Some(look) = CHECK.with(|c| c.borrow().as_ref().map(|c| c.look)) {
        let found = look(h, name);
        CHECK.with(|c| c.borrow_mut().as_mut().map(|c| c.found.extend(found)));
        return;
    }
    if skipped(name) {
        return;
    }
    super::pixels::one_at_a_time();
    let img = h.render().expect("render");
    let bare = img.pixels().filter(|p| p.0[3] != 255).count();
    assert_eq!(bare, 0, "{name}: pixels that nothing was painted on");
    img.save(dir.join(format!("{name}.png"))).expect("save png");
}

pub fn all(dir: &Path) {
    if !linting() {
        std::fs::create_dir_all(dir).unwrap();
    }
    let none = |_: &mut Harness<'static, App>| {};
    shot(dir, "01-main-dark", FakeBackend::seeded(), none);
    let light = FakeBackend::seeded();
    light.update(|s| s.me.theme = ThemeChoice::Light);
    shot(dir, "02-main-light", light, none);
    shot(dir, "03-empty", FakeBackend::empty(), none);

    tours::all(dir);

    preview::all(dir);
    viewer::all(dir);
    pictures::all(dir);
    page_viewer::all(dir);
    let f = FakeBackend::seeded();
    f.update(|s| {
        let p = sample_preview(s);
        s.transfer = TransferState::Ready(p);
    });
    shot(dir, "05-running", f.clone(), |h| {
        f.update(|s| {
            s.transfer = TransferState::Running {
                done: 4_200_000,
                total: 9_800_000,
                files: 42,
                current: "app/src/plants/tomato.rs".into(),
                // A Windows clock counts from boot, so it may not reach back that far.
                started: Instant::now()
                    .checked_sub(Duration::from_secs(754))
                    .unwrap_or_else(Instant::now),
                left: Some(Duration::from_secs(1_500)),
            }
        });
        h.run_ok();
    });
    let f = FakeBackend::seeded();
    f.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    shot(dir, "06-finished", f.clone(), |h| {
        f.update(|s| {
            s.transfer = TransferState::Finished(Summary {
                files: 42,
                folders: 0,
                bytes: 9_800_000,
                removed: 2,
                took_ms: 3_100,
                failures: vec![Failure {
                    folder: "app".into(),
                    rel: "app/locked.db".into(),
                    why: "The file is in use.".into(),
                    place: Place::Peer,
                    part_gone: false,
                }],
                unticked: 0,
            })
        });
        h.run_ok();
    });

    shot(dir, "07-confirm-delete", FakeBackend::seeded(), |h| {
        h.get_by_label("Delete project").click_accesskit();
    });
    shot(dir, "08-confirm-run", FakeBackend::seeded(), |h| {
        h.get_by_label("Run Fetch dependencies").click_accesskit();
    });
    shot(dir, "09-computers", FakeBackend::seeded(), |h| {
        super::open_computers(h);
        fixed_address(h);
    });
    let f = FakeBackend::seeded();
    f.update(super::with_relay);
    shot(dir, "09b-computers-through", f, |h| {
        super::open_computers(h);
        fixed_address(h);
    });
    pairing::all(dir);
    ignores::all(dir);
    settings::all(dir);
    shot(dir, "14-new-project", FakeBackend::seeded(), |h| {
        h.get_by_label("New project").click_accesskit();
    });
    let f = FakeBackend::seeded();
    f.update(|s| s.peers[0].online = false);
    shot(dir, "15-peer-offline", f, none);
    let f = FakeBackend::seeded();
    f.update(|s| {
        s.peers[0].peer.granted = Default::default();
        s.remote_projects.clear();
    });
    shot(dir, "15b-peer-shares-nothing", f, none);
    shot(dir, "16-command-editor", FakeBackend::seeded(), |h| {
        h.get_by_label("Add command").click_accesskit();
    });
    chains::all(dir);
    chains_elsewhere::all(dir);
    notifications::all(dir);
    help_search::all(dir);
    suggestions::all(dir);
    file_grants::all(dir);
    compare::all(dir);
    environment::all(dir);
    chain_tasks::all(dir);
    scratchpad::all(dir);
    scratchpad::files(dir);
    scratchpad::low(dir);
    note_versions::all(dir);
    approvals::all(dir);
    history::all(dir);
    commands::all(dir);
    organize::all(dir);
    compact::all(dir);
    inputs::all(dir);
    types::all(dir);
    secrets::all(dir);
    proposed::all(dir);
    required::all(dir);
    files::all(dir);
    update::all(dir);
    batch::all(dir);
    menus::all(dir);
    groups::all(dir);
    home::all(dir);
    remote::all(dir);
    pull::all(dir);
    between::all(dir);
    continuous::all(dir);
    small::all(dir);
    themes::all(dir);
    proposals::all(dir);
    shot(
        dir,
        "17-confirm-send-everything",
        FakeBackend::seeded(),
        |h| {
            h.get_by_label("Send everything").click_accesskit();
        },
    );
    shot(dir, "18-activity-open", FakeBackend::seeded(), |h| {
        h.get_by_label_contains("Activity").click_accesskit();
    });
    let f = FakeBackend::seeded();
    f.update(|s| {
        s.address_error = Some(project_transfer::address::NOT_LOCAL.into());
    });
    shot(dir, "20-computers-address-error", f, |h| {
        super::open_computers(h)
    });
    for (name, label) in [
        ("21-hover-push", "Push to Desktop Swift Heron"),
        ("21b-hover-quiet", "Add folder"),
        ("21c-hover-row", "tide-tables"),
        ("21d-hover-button", "Add command"),
        ("21e-hover-icon", "Settings"),
    ] {
        shot(dir, name, FakeBackend::seeded(), |h| {
            h.get_by_label(label).hover();
        });
    }
    shot(dir, "22-description-editing", FakeBackend::seeded(), |h| {
        h.get_by_label("Description").focus();
    });
    // A word longer than the box still wraps inside it.
    let f = FakeBackend::seeded();
    f.update(|s| {
        s.projects[0]
            .description
            .text
            .push_str(&"-and-more".repeat(20))
    });
    let mut h = window(f, [900.0, 720.0]);
    h.run_ok();
    finish(dir, "22b-description-narrow", &mut h);
    // The smallest window, with the activity strip open: everything shrinks.
    let mut h = window(FakeBackend::seeded(), [900.0, 600.0]);
    h.state_mut().view.activity_open = true;
    h.run_ok();
    finish(dir, "01b-main-smallest", &mut h);
    let _ = Action::Execute;
}

/// The real interfaces differ per machine; screenshots show a stand-in.
fn fixed_address(h: &mut Harness<'static, App>) {
    h.run_ok();
    let view = &mut h.state_mut().view;
    view.my_addresses = Some(vec!["192.168.1.20:47820".into()]);
    let program = "/Applications/Project Transfer.app/Contents/MacOS/project-transfer";
    view.program = Some(program.into());
}
