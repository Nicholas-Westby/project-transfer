//! Links side by side of which one goes once it did what it is for, such as
//! Stop with the run it ends: the keyboard goes on to the one after it, or
//! to the one that takes its place. On nothing, the next Tab would start at
//! the top of the window.

use super::held_keys::{app, press, running};
use crate::ui_support::FakeBackend;
use crate::ui_support::a11y::focused_name;
use crate::ui_support::remote::HOOKS;
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Action, PastRun, UiState};
use project_transfer::model::groups::Row;
use project_transfer::ui::App;

type H = Harness<'static, App>;

#[test]
fn stop_goes_on_to_history_and_history_to_edit() {
    let past = |s: &mut UiState| {
        let run = PastRun::new(s.projects[0].id, Row::Here(HOOKS), "You".into());
        s.history.start(run);
    };
    let row = |h: &H, verb: &str| {
        let name = format!("{verb} Install git hooks");
        assert_eq!(focused_name(h), name);
    };
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        past(s);
        running(s);
    });
    let mut h = app(fake.clone());
    press(&mut h, "Stop Install git hooks");
    assert_eq!(fake.actions(), [Action::StopCommand(HOOKS)]);
    fake.update(|s| {
        s.command_runs.remove(&HOOKS);
    });
    h.run_ok();
    row(&h, "History of");
    // Its sheet clears what it showed.
    h.key_press(Key::Enter);
    h.run_ok();
    press(&mut h, "Clear history");
    press(&mut h, "Clear these runs");
    fake.update(|s| s.history = Default::default());
    h.run_ok();
    row(&h, "Edit");
}

#[test]
fn unlink_goes_on_to_edit() {
    let fake = FakeBackend::seeded();
    let link = |to: Option<uuid::Uuid>| {
        fake.update(|s| {
            let all = &mut s.projects[0].commands;
            all.iter_mut().find(|c| c.id == HOOKS).unwrap().linked_to = to;
        });
    };
    link(Some(uuid::Uuid::from_u128(90)));
    let mut h = app(fake.clone());
    press(&mut h, "Unlink Install git hooks");
    link(None);
    h.run_ok();
    assert_eq!(focused_name(&h), "Edit Install git hooks");
}

/// And back: the two stand in each other's place.
#[test]
fn select_goes_on_to_stop_selecting() {
    let mut h = app(FakeBackend::seeded());
    press(&mut h, "Select");
    assert_eq!(focused_name(&h), "Stop selecting");
    h.key_press(Key::Enter);
    h.run_ok();
    assert_eq!(focused_name(&h), "Select");
}

/// With some projects ticked both are there, and each goes when pressed.
#[test]
fn select_all_and_clear_selection_go_on_to_each_other() {
    let mut h = app(FakeBackend::seeded());
    press(&mut h, "Select");
    h.get_by_role_and_label(Role::CheckBox, "tide-tables")
        .focus();
    h.run_ok();
    h.key_press(Key::Space);
    h.run_ok();
    press(&mut h, "Clear selection");
    assert_eq!(focused_name(&h), "Select all");
    h.key_press(Key::Enter);
    h.run_ok();
    assert_eq!(focused_name(&h), "Clear selection");
    h.key_press(Key::Enter);
    h.run_ok();
    assert_eq!(focused_name(&h), "Select all");
}
