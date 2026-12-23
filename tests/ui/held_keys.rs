//! A button pressed with the keyboard that turns itself off for what it
//! started keeps the keyboard, or hands it to what takes its place: egui
//! takes the keyboard off a control drawn off, and it would land nowhere.

use crate::ui_support::a11y::focused_name;
use crate::ui_support::remote::{self, HOOKS};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build, sample_preview};
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{CommandRun, RunStatus, TransferState, UpdateState};
use project_transfer::net::FilePart;
use project_transfer::ui::App;
use project_transfer::viewer::{Copies, FileAsk, FileView, Shown};
use std::path::PathBuf;
use std::sync::Arc;

type H = Harness<'static, App>;

fn app(fake: Arc<FakeBackend>) -> H {
    let mut h = build(fake, Box::new(NoPicker), SIZE, 1.0, false);
    h.run_ok();
    h
}

/// Presses `label` with the keyboard.
fn press(h: &mut H, label: &str) {
    h.get_by_role_and_label(Role::Button, label).focus();
    h.run_ok();
    assert_eq!(focused_name(h), label);
    h.key_press(Key::Enter);
    h.run_ok();
}

fn off(h: &H, label: &str) -> bool {
    let b = h.get_by_role_and_label(Role::Button, label);
    b.accesskit_node().is_disabled()
}

/// The viewer on two copies of notes.txt that differ at line 7 and at
/// lines 120 to 121.
fn viewing() -> H {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    let here: Vec<String> = (1..=150).map(|n| format!("line {n} of the file")).collect();
    let mut there = here.clone();
    there[6] = "line 7, changed".into();
    there.drain(119..121);
    let (here, there) = (here.join("\n"), there.join("\n"));
    let part = |t: &str| {
        Some(Ok(FilePart {
            size: t.len() as u64,
            mtime_ms: 0,
            bytes: t.as_bytes().to_vec(),
        }))
    };
    let shown = Shown::build(part(&here), part(&there));
    fake.update(|s| {
        s.file_view = Some(FileView {
            ask: FileAsk {
                peer: uuid::Uuid::from_u128(2),
                project: uuid::Uuid::from_u128(10),
                folder: uuid::Uuid::from_u128(20),
                local_root: PathBuf::from("/Users/jdoe/Dev/garden-planner/app"),
                rel: "notes.txt".into(),
                copies: Copies::Both,
            },
            opened: 1,
            shown: Some(Arc::new(shown)),
        })
    });
    app(fake)
}

#[test]
fn next_difference_keeps_the_keyboard_once_at_the_last() {
    let mut h = viewing();
    press(&mut h, "Next difference");
    h.key_press(Key::Enter);
    h.run_ok();
    assert!(off(&h, "Next difference"), "at the last difference");
    assert_eq!(focused_name(&h), "Next difference");
    h.key_press(Key::Tab);
    h.run_ok();
    assert_ne!(focused_name(&h), "", "Tab goes on from there");
}

fn running(s: &mut project_transfer::core::UiState) {
    let run = CommandRun {
        id: uuid::Uuid::new_v4(),
        lines: Vec::new(),
        status: RunStatus::Running,
        input: None,
        asked_by: None,
        waiting: false,
        gated: false,
        sending: None,
        at: None,
        clock: Default::default(),
    };
    s.command_runs.insert(HOOKS, run);
}

#[test]
fn run_keeps_the_keyboard_while_the_command_runs() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.command_runs.remove(&HOOKS);
    });
    let mut h = app(fake.clone());
    press(&mut h, "Run Install git hooks");
    fake.update(running);
    h.run_ok();
    assert!(off(&h, "Run Install git hooks"));
    assert_eq!(focused_name(&h), "Run Install git hooks");
    // Pressed again while off, it starts nothing.
    let asked = fake.actions().len();
    h.key_press(Key::Enter);
    h.run_ok();
    assert_eq!(fake.actions().len(), asked, "{:?}", fake.actions());
}

#[test]
fn check_for_updates_keeps_the_keyboard_while_it_checks() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.update = UpdateState::Ready);
    let mut h = app(fake.clone());
    press(&mut h, "Settings");
    press(&mut h, "Check for updates");
    fake.update(|s| s.update = UpdateState::Checking);
    h.run_ok();
    assert_eq!(focused_name(&h), "Check for updates");
}

#[test]
fn a_remote_run_keeps_the_keyboard_while_it_runs() {
    let fake = FakeBackend::seeded();
    fake.update(|s| remote::offered(s, "./token.sh"));
    let mut h = app(fake.clone());
    press(&mut h, "Run API token");
    fake.update(|s| remote::token_run(s, &[], RunStatus::Running));
    h.run_ok();
    assert!(off(&h, "Run API token"));
    assert_eq!(focused_name(&h), "Run API token");
}

#[test]
fn adding_a_pattern_puts_the_keyboard_back_in_the_field() {
    let fake = FakeBackend::seeded();
    let mut h = app(fake);
    press(&mut h, "Settings");
    h.get_by_label("Ignore list").click_accesskit();
    h.run();
    let field = h.get_by_role_and_label(Role::TextInput, "New pattern");
    field.focus();
    field.type_text("*.bak");
    h.run_ok();
    press(&mut h, "Add pattern");
    h.run_ok();
    assert_eq!(focused_name(&h), "New pattern", "ready for the next one");
}

#[test]
fn a_pull_keeps_the_keyboard_through_its_sheet() {
    for (label, offered) in [("Run Pull files", true), ("Pull seed-catalog", false)] {
        let fake = FakeBackend::seeded();
        if offered {
            fake.update(remote::pull_offered);
        }
        let mut h = app(fake.clone());
        press(&mut h, label);
        fake.update(|s| s.transfer = TransferState::Preparing);
        h.run_ok();
        h.run_ok();
        assert_ne!(focused_name(&h), "", "{label}: while it prepares");
        fake.update(|s| s.transfer = TransferState::Idle);
        h.run_ok();
        h.run_ok();
        assert_eq!(focused_name(&h), label, "once it is done");
    }
}
