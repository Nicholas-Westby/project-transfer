//! Ticking several projects in the list and transferring them together:
//! what the window sends, and what its batch sheets say.

use crate::ui_support::a11y::line;
use crate::ui_support::batch::{finished_batch, id, push_batch, sync_batch};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::Modifiers;
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, BatchStep, ItemState, TransferState};
use project_transfer::model::TransferKind;
use project_transfer::transfer::BatchRequest;
use project_transfer::ui::App;
use std::sync::Arc;

/// The seed with Select clicked, so each row has a box to tick.
fn selecting() -> (Arc<FakeBackend>, Harness<'static, App>) {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Select").click();
    h.run();
    (fake, h)
}

fn tick(h: &mut Harness<'static, App>, name: &str) {
    h.get_by_role_and_label(Role::CheckBox, name).click();
    h.run();
}

fn ticked(h: &Harness<'static, App>, name: &str) -> bool {
    let row = h.get_by_role_and_label(Role::CheckBox, name);
    row.accesskit_node().toggled() == Some(Toggled::True)
}

fn batch_asked(fake: &FakeBackend) -> BatchRequest {
    match &fake.actions()[..] {
        [Action::PrepareBatch(req)] => req.clone(),
        other => panic!("expected one PrepareBatch, got {other:?}"),
    }
}

#[test]
fn ticked_projects_push_together_in_the_lists_order() {
    let (fake, mut h) = selecting();
    tick(&mut h, "tide-tables");
    tick(&mut h, "garden-planner");
    h.get_by_label("2 projects selected");
    h.get_by_label("Push to Desktop Swift Heron").click();
    h.run();
    let want = BatchRequest {
        peer: id(2),
        kind: TransferKind::Push,
        projects: vec![id(10), id(11)],
        send_everything: false,
    };
    assert_eq!(batch_asked(&fake), want);
}

#[test]
fn a_push_leaves_out_a_project_only_on_the_other_computer() {
    let (fake, mut h) = selecting();
    tick(&mut h, "garden-planner");
    tick(&mut h, "seed-catalog");
    h.get_by_label("Leaves out seed-catalog, with no folder on this computer.");
    h.get_by_label("Push to Desktop Swift Heron").click();
    h.run();
    assert_eq!(batch_asked(&fake).projects, vec![id(10)]);
}

#[test]
fn a_pull_takes_projects_the_other_computer_has_and_sync_takes_all() {
    let (fake, mut h) = selecting();
    h.get_by_label("Select all").click();
    h.run();
    h.get_by_label("Leaves out tide-tables, which isn't on Desktop Swift Heron.");
    h.get_by_label("Pull from Desktop Swift Heron").click();
    h.run();
    assert_eq!(batch_asked(&fake).projects, vec![id(10), id(12)]);
    let (fake, mut h) = selecting();
    h.get_by_label("Select all").click();
    h.run();
    h.get_by_label("Sync with Desktop Swift Heron").click();
    h.run();
    let req = batch_asked(&fake);
    assert_eq!(req.kind, TransferKind::Sync);
    assert_eq!(req.projects, vec![id(10), id(11), id(12)]);
}

#[test]
fn nothing_ticked_starts_nothing_and_stopping_shows_one_project_again() {
    let (fake, mut h) = selecting();
    h.get_by_label("No projects selected");
    h.get_by_label("Tick a project first.");
    let push = h.get_by_label("Push to Desktop Swift Heron");
    assert!(push.accesskit_node().is_disabled());
    h.get_by_label("Stop selecting").click();
    h.run();
    assert!(h.state().view.selection.is_none());
    h.get_by_label("Delete project");
    assert!(fake.actions().is_empty());
}

#[test]
fn escape_stops_selecting_unless_it_closes_something_first() {
    let (_fake, mut h) = selecting();
    h.get_by_label("Send everything").click();
    h.run();
    assert!(h.state().view.confirm.is_some());
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().view.confirm.is_none());
    assert!(
        h.state().view.selection.is_some(),
        "Escape closed the question"
    );
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().view.selection.is_none());
}

#[test]
fn ctrl_click_ticks_the_project_shown_and_the_one_clicked() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake);
    h.get_by_label("tide-tables")
        .click_modifiers(Modifiers::COMMAND);
    h.run();
    assert!(ticked(&h, "garden-planner") && ticked(&h, "tide-tables"));
    assert!(!ticked(&h, "seed-catalog"));
}

#[test]
fn ctrl_click_on_a_project_only_on_the_other_computer_ticks_it_too() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    h.get_by_label("seed-catalog")
        .click_modifiers(Modifiers::COMMAND);
    h.run();
    assert!(ticked(&h, "garden-planner") && ticked(&h, "seed-catalog"));
    // A plain click there shows nothing and starts nothing.
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    h.get_by_label("seed-catalog").click();
    h.run();
    assert!(h.state().view.selection.is_none());
    assert!(fake.actions().is_empty());
}

#[test]
fn shift_click_ticks_every_project_between_two() {
    let (_fake, mut h) = selecting();
    tick(&mut h, "garden-planner");
    h.get_by_role_and_label(Role::CheckBox, "seed-catalog")
        .click_modifiers(Modifiers::SHIFT);
    h.run();
    for name in ["garden-planner", "tide-tables", "seed-catalog"] {
        assert!(ticked(&h, name), "{name}");
    }
}

#[test]
fn the_preview_names_every_project_and_confirms_them_all_at_once() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.transfer = TransferState::Batch(sync_batch(s)));
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Sync 2 of 3 projects with Desktop Swift Heron");
    // Minutes of comparing aren't lost to a stray Escape.
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(fake.actions().is_empty());
    h.get_by_label_contains("Sync chose to pull: 3 files have newer changes");
    h.get_by_label_contains("Permission denied");
    h.get_by_label("Left out");
    // garden-planner's 319 ticked changes and seed-catalog's 3; removals
    // go red.
    h.get_by_label("Sync 322 file changes with Desktop Swift Heron")
        .click();
    h.run();
    assert_eq!(fake.actions(), vec![Action::Execute]);
}

#[test]
fn a_batch_with_nothing_to_do_only_closes() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let mut b = push_batch(s);
        b.items.remove(0);
        s.transfer = TransferState::Batch(b);
    });
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Nothing to push. Desktop Swift Heron already matches this computer.");
    h.get_by_label("Already matches");
    h.get_by_label("Explain a path…").click();
    h.run_ok();
    h.get_by_label("Inside tide-tables / tide-tables");
    h.get_by_label("Relative path").focus();
    h.get_by_label("Relative path").type_text("bin/out");
    h.run_ok();
    h.get_by_label("Check path").click();
    h.run_ok();
    h.get_by_label("Ignored · Built-in pattern · bin/");
    h.get_by_label("Close").click();
    h.run_ok();
    h.get_by_label("Done").click();
    h.run();
    assert_eq!(fake.actions(), vec![Action::DismissTransfer]);
}

#[test]
fn a_project_that_removes_files_shows_them_and_a_file_opens_in_the_viewer() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.transfer = TransferState::Batch(push_batch(s)));
    let mut h = ui_harness(fake.clone());
    // garden-planner removes files, so its lists are open from the start.
    line(&h, "todo.txt").click();
    h.run();
    match &fake.actions()[..] {
        [Action::OpenFile(ask)] => {
            assert_eq!((ask.project, ask.rel.as_str()), (id(10), "todo.txt"));
        }
        other => panic!("expected one OpenFile, got {other:?}"),
    }
}

#[test]
fn running_names_the_project_in_hand_and_cancels() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let mut b = sync_batch(s);
        b.items[0].state = ItemState::Done(Default::default());
        b.items[2].state = ItemState::Running;
        b.step = BatchStep::Running(project_transfer::core::Underway {
            done: 1_000,
            total: 2_000,
            files: 4,
            current: "seeds.csv".into(),
            started: std::time::Instant::now(),
            left: None,
        });
        s.transfer = TransferState::Batch(b);
    });
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Syncing 2 projects with Desktop Swift Heron");
    h.get_by_label("Pulling seed-catalog, 2 of 2");
    h.get_by_label("Cancel transfer").click();
    h.run();
    assert_eq!(fake.actions(), vec![Action::CancelTransfer]);
}

#[test]
fn the_result_says_what_each_project_did() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.transfer = TransferState::Batch(finished_batch(s)));
    let mut h = ui_harness(fake.clone());
    h.get_by_label("The transfers stopped");
    h.get_by_label_contains("Pushed 42 files to Desktop Swift Heron in 3.1 s.");
    h.get_by_label("1 file could not be written on Desktop Swift Heron:");
    h.get_by_label("Already matched.");
    h.get_by_label_contains("Stopped: Desktop Swift Heron closed the connection.");
    h.get_by_label("Not started.");
    h.get_by_label("Done").click();
    h.run();
    assert_eq!(fake.actions(), vec![Action::DismissTransfer]);
}
