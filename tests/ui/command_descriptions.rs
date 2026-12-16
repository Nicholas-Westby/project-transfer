//! A command's description: typed in its sheets, and shown under the
//! command, in its run sheet and in the list of shared commands.

use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::command_text::{CommandText, MAX_COMMAND_DESCRIPTION_CHARS};
use project_transfer::core::Action;
use project_transfer::model::{Os, SharedCommand};
use project_transfer::ui::{App, Backend};
use std::sync::Arc;
use uuid::Uuid;

const DESCRIBE: &str = "Description (optional)";
/// What the seed's Fetch dependencies command is for.
const FETCH: &str = "Installs the packages the app needs.";

fn type_into(h: &mut Harness<'static, App>, field: &str, text: &str) {
    let f = h.get_by_role_and_label(Role::TextInput, field);
    f.focus();
    f.type_text(text);
    h.run();
}

/// The sheet's own button, drawn after the one that opened it.
fn click_last_button(h: &mut Harness<'static, App>, label: &str) {
    h.get_all_by_role_and_label(Role::Button, label)
        .last()
        .unwrap()
        .click();
    h.run();
}

fn open_add(h: &mut Harness<'static, App>) {
    h.get_by_label("Add command").click();
    h.run();
}

/// The seed with a shared Release command that says what it does.
fn with_release() -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.shared_commands = vec![SharedCommand {
            local: None,
            id: Uuid::from_u128(40),
            label: "Release".into(),
            line: "./release.sh".into(),
            description: "Tags and publishes a release.".into(),
            input_types: Vec::new(),
            created_on: Os::current(),
            updated_at_ms: 1,
            deleted: false,
        }]
    });
    fake
}

#[test]
fn a_new_commands_description_goes_with_it() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    open_add(&mut h);
    type_into(&mut h, "Label", "Release");
    type_into(&mut h, DESCRIBE, " Tags and publishes a release. ");
    type_into(&mut h, "Command", "./release.sh");
    click_last_button(&mut h, "Add command");
    let p = fake.snapshot().projects[0].id;
    let text =
        CommandText::new("Release", "./release.sh").described("Tags and publishes a release.");
    assert_eq!(fake.actions(), vec![Action::AddCommand(p, text)]);
}

#[test]
fn the_description_box_sits_between_the_label_and_the_command() {
    let mut h = ui_harness(FakeBackend::seeded());
    open_add(&mut h);
    let rect =
        |h: &Harness<'static, App>, name| h.get_by_role_and_label(Role::TextInput, name).rect();
    let (label, describe, command) = (rect(&h, "Label"), rect(&h, DESCRIBE), rect(&h, "Command"));
    assert!(label.bottom() < describe.top() && describe.bottom() < command.top());
}

#[test]
fn the_description_box_takes_no_more_than_fits_under_a_command() {
    let mut h = ui_harness(FakeBackend::seeded());
    open_add(&mut h);
    type_into(
        &mut h,
        DESCRIBE,
        &"x".repeat(MAX_COMMAND_DESCRIPTION_CHARS + 10),
    );
    let kept = h
        .get_by_role_and_label(Role::TextInput, DESCRIBE)
        .value()
        .unwrap();
    assert_eq!(kept.chars().count(), MAX_COMMAND_DESCRIPTION_CHARS);
}

#[test]
fn editing_a_command_starts_from_its_description() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    // Fetch dependencies is the seed's second command.
    h.get_by_label("Edit Fetch dependencies").click();
    h.run();
    let shown = h.get_by_role_and_label(Role::TextInput, DESCRIBE).value();
    assert_eq!(shown.as_deref(), Some(FETCH));
    type_into(&mut h, DESCRIBE, " Run it first.");
    click_last_button(&mut h, "Save command");
    let s = fake.snapshot();
    let c = &s.projects[0].commands[1];
    let text = CommandText::new("Fetch dependencies", "make deps")
        .described(format!("{FETCH} Run it first."));
    assert_eq!(
        fake.actions(),
        vec![Action::EditCommand(s.projects[0].id, c.id, text)]
    );
}

#[test]
fn a_commands_description_shows_under_it() {
    let h = ui_harness(FakeBackend::seeded());
    let run = h.get_by_label("Run Fetch dependencies").rect();
    let said = h.get_by_label(FETCH).rect();
    assert!(said.top() >= run.bottom(), "{said:?} under {run:?}");
    assert!(
        (said.left() - run.left()).abs() < 1.0,
        "lined up with the button"
    );
}

#[test]
fn the_run_sheet_says_what_the_command_is_for() {
    let mut h = ui_harness(FakeBackend::seeded());
    h.get_by_label("Run Fetch dependencies").click();
    h.run();
    h.get_by_label("Run Fetch dependencies?");
    // The sheet's own, past the one under the command behind it.
    assert_eq!(h.get_all_by_label(FETCH).count(), 2);
}

#[test]
fn the_shared_commands_say_what_each_is_for() {
    let mut h = ui_harness(with_release());
    open_add(&mut h);
    h.get_by_label("Shared commands").click();
    h.run();
    h.get_by_label("Tags and publishes a release.");
}

#[test]
fn editing_a_shared_command_saves_its_description() {
    let fake = with_release();
    let mut h = ui_harness(fake.clone());
    open_add(&mut h);
    h.get_by_label("Shared commands").click();
    h.run();
    h.get_by_label("Edit shared command Release").click();
    h.run();
    type_into(&mut h, DESCRIBE, " Then posts the notes.");
    click_last_button(&mut h, "Save shared command");
    let text = CommandText::new("Release", "./release.sh")
        .described("Tags and publishes a release. Then posts the notes.");
    let id = Uuid::from_u128(40);
    assert_eq!(fake.actions(), vec![Action::EditSharedCommand(id, text)]);
}
