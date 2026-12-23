//! Typed inputs of a command another computer runs: the values are held
//! to the types that computer says the inputs have before they are sent.

use crate::ui_support::remote::{self, DESKTOP, TOKEN};
use crate::ui_support::typed::{rub_out, type_into, typed};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;
use project_transfer::model::Os;
use project_transfer::protocol::RunOf;
use project_transfer::ui::{App, Backend};
use std::sync::Arc;

/// The seed with Desktop Swift Heron's `API token` asking for a number of
/// days of the type `id`.
fn offered(id: &str) -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        remote::offered(s, "./token.sh \"$INPUT_DAYS\"");
        let all = s.remote_commands.get_mut(&DESKTOP).unwrap();
        all[0].input_types = vec![typed("INPUT_DAYS", id)];
    });
    fake
}

fn run_token(h: &mut Harness<'static, App>) {
    // The dialog's, when one shows over the row of the same name.
    let run = h.get_all_by_role_and_label(Role::Button, "Run API token");
    run.last().unwrap().click();
    h.run();
}

fn sent(fake: &FakeBackend, days: &str) -> Vec<Action> {
    vec![Action::RunRemote {
        peer: DESKTOP,
        run: RunOf {
            project: fake.snapshot().projects[0].id,
            command: TOKEN,
            chain: None,
            inputs: vec![("INPUT_DAYS".into(), days.into())],
        },
        files: vec![],
    }]
}

#[test]
fn a_remote_commands_values_are_held_to_its_types_before_they_are_sent() {
    let fake = offered("integer");
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Run API token").click();
    h.run();
    h.get_by_label("A whole number, such as 42.");
    type_into(&mut h, "Days", "seven");
    run_token(&mut h);
    assert!(fake.actions().is_empty(), "a misfit is not sent");
    h.get_by_label("Must be a whole number, such as 42.");
    h.get_by_label("Run API token on Desktop Swift Heron");

    h.get_by_role_and_label(Role::TextInput, "Days").focus();
    h.run();
    rub_out(&mut h, "seven".len());
    type_into(&mut h, "Days", "7");
    run_token(&mut h);
    assert_eq!(fake.actions(), sent(&fake, "7"));
}

/// Once sent, the sheet is gone and what was typed with it. A computer with
/// Windows would turn this value down (`input_types::from_afar`).
#[test]
fn a_value_that_windows_takes_from_no_other_computer_is_said_before_it_is_sent() {
    let fake = offered("text");
    let on = |os| {
        fake.update(|s| s.remote_commands.get_mut(&DESKTOP).unwrap()[0].os = os);
    };
    on(Os::Windows);
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Run API token").click();
    h.run();
    type_into(&mut h, "Days", "7!");
    run_token(&mut h);
    assert!(fake.actions().is_empty(), "it would be turned down there");
    h.get_by_label_contains("Can't hold `!`: the computer that runs this command has Windows");
    let field = h.get_by_role_and_label(Role::TextInput, "Days");
    assert_eq!(field.value().as_deref(), Some("7!"));

    // Any other system takes it.
    on(Os::Linux);
    h.run();
    run_token(&mut h);
    assert_eq!(fake.actions(), sent(&fake, "7!"));
}

#[test]
fn a_type_this_version_does_not_know_is_left_to_the_computer_that_runs_it() {
    // Desktop Swift Heron runs a newer version, with a type this one lacks.
    let fake = offered("phase_of_the_moon");
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Run API token").click();
    h.run();
    h.get_by_label("A type only a newer version of Project Transfer knows.");
    type_into(&mut h, "Days", "waxing");
    run_token(&mut h);
    assert_eq!(fake.actions(), sent(&fake, "waxing"));
}
