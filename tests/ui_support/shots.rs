//! Renders each screen and dialog to PNG files for a person to look at.

mod batch;
mod commands;
mod files;
mod inputs;
mod menus;
mod preview;
mod pull;
mod remote;
mod small;
mod types;
mod update;
mod viewer;

use super::{FakeBackend, SIZE, sample_preview, with_pair_prompt};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Action, OutgoingPairView, PairState, PromptState, TransferState};
use project_transfer::model::ThemeChoice;
use project_transfer::net::Place;
use project_transfer::transfer::projects::now_ms;
use project_transfer::transfer::{Failure, Summary};
use project_transfer::ui::{App, FolderPicker};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct FixedPicker;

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

thread_local! {
    /// While the lint runs, what it found so far; None while drawing.
    static LINT: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

fn linting() -> bool {
    LINT.with(|l| l.borrow().is_some())
}

/// `UI_SHOTS_ONLY=17` renders only the shots whose names start so. The
/// lint looks at every one.
fn skipped(name: &str) -> bool {
    !linting() && std::env::var("UI_SHOTS_ONLY").is_ok_and(|only| !name.starts_with(&only))
}

/// Lays every screen out, undrawn, and returns what `lint::faults` finds
/// in each one's tree.
pub fn lint_all() -> Vec<String> {
    LINT.with(|l| *l.borrow_mut() = Some(Vec::new()));
    all(Path::new("unused"));
    LINT.with(|l| l.borrow_mut().take()).unwrap_or_default()
}

/// A window for a screen, drawn only when pictures are wanted.
fn window(fake: Arc<FakeBackend>, size: [f32; 2]) -> Harness<'static, App> {
    super::build(fake, Box::new(FixedPicker), size, 2.0, !linting())
}

/// Saves the picture of the screen `name`, or checks its tree.
fn finish(dir: &Path, name: &str, h: &mut Harness<'static, App>) {
    if linting() {
        let found = super::lint::faults(h, name);
        LINT.with(|l| l.borrow_mut().as_mut().map(|all| all.extend(found)));
        return;
    }
    super::pixels::one_at_a_time();
    let img = h.render().expect("render");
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

    preview::all(dir);
    viewer::all(dir);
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
    shot(dir, "10-pair-setup", FakeBackend::seeded(), |h| {
        super::open_computers(h);
        h.get_by_label("Pair Mini Brisk Lynx").click_accesskit();
    });
    let f = FakeBackend::seeded();
    f.update(|s| {
        s.pairing = Some(OutgoingPairView {
            target_name: "Mini Brisk Lynx".into(),
            code: Some("481 205".into()),
            state: PairState::Confirm,
            other_accepted: false,
            answer_by_ms: Some(now_ms() + 101_500),
        })
    });
    shot(dir, "11-pair-confirm", f, none);
    let f = FakeBackend::seeded();
    f.update(|s| {
        s.pairing = Some(OutgoingPairView {
            target_name: "Mini Brisk Lynx".into(),
            code: Some("481 205".into()),
            state: PairState::Waiting,
            other_accepted: false,
            answer_by_ms: None,
        })
    });
    shot(dir, "11b-pair-waiting", f, none);
    let f = FakeBackend::seeded();
    f.update(|s| {
        with_pair_prompt(s);
        s.pair_prompt.as_mut().unwrap().answer_by_ms = Some(now_ms() + 20_500);
    });
    shot(dir, "12-pair-prompt", f, none);
    let f = FakeBackend::seeded();
    f.update(|s| {
        with_pair_prompt(s);
        if let Some(p) = &mut s.pair_prompt {
            p.state = PromptState::Waiting;
        }
    });
    shot(dir, "12b-pair-prompt-waiting", f, none);
    shot(dir, "13-settings", FakeBackend::seeded(), |h| {
        h.get_by_label("Settings").click_accesskit();
        h.run_ok();
        fixed_address(h);
    });
    let f = FakeBackend::seeded();
    f.update(|s| s.me.extra_ignores = vec!["*.log".into(), "app/exports/".into()]);
    shot(dir, "13b-settings-patterns", f, |h| {
        h.get_by_label("Settings").click_accesskit();
        fixed_address(h);
        h.get_by_label("Add to always include").scroll_to_me();
    });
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
    commands::all(dir);
    inputs::all(dir);
    types::all(dir);
    files::all(dir);
    update::all(dir);
    batch::all(dir);
    menus::all(dir);
    remote::all(dir);
    pull::all(dir);
    small::all(dir);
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
    h.state_mut().view.my_addresses = Some(vec!["192.168.1.20:47820".into()]);
}
