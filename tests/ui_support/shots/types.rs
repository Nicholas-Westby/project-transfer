//! Types of input: chosen in a command's editor, held to in the run
//! sheets, and made in Settings.

use super::{FakeBackend, shot};
use crate::ui_support::remote::{self, DESKTOP};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::commands::command_hash;
use project_transfer::input_types::{CustomType, InputType, TypedInput};
use project_transfer::model::{Command, Os, ThemeChoice};
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;

const DEPLOY: &str = "./deploy.sh --ticket \"$INPUT_TICKET\" --day \"$INPUT_DAY\" \
                      --copies \"$INPUT_COPIES\" --dry-run \"$INPUT_DRY_RUN\" \
                      --config \"$INPUT_CONFIG_FILE\"";

fn ticket() -> CustomType {
    CustomType {
        id: uuid::Uuid::from_u128(900),
        name: "Ticket number".into(),
        pattern: r"[A-Z]{2}-\d{4}".into(),
        ignore_case: false,
        several_lines: false,
        allow_empty: false,
        valid: vec!["AB-1234".into(), "QA-0042".into()],
        invalid: vec!["ab-1234".into(), "AB1234".into()],
    }
}

fn typed(var: &str, kind: InputType) -> TypedInput {
    TypedInput {
        var: var.into(),
        kind,
    }
}

fn types() -> Vec<TypedInput> {
    vec![
        typed("INPUT_TICKET", InputType::Custom(ticket())),
        typed("INPUT_DAY", InputType::builtin("date")),
        typed("INPUT_COPIES", InputType::builtin("integer")),
        typed("INPUT_DRY_RUN", InputType::builtin("boolean")),
        typed("INPUT_CONFIG_FILE", InputType::builtin("path")),
    ]
}

/// The seed with a Deploy command whose inputs each have a type, and the
/// type made in Settings that one of them uses.
fn with_deploy() -> Arc<FakeBackend> {
    let mut c = Command {
        id: uuid::Uuid::from_u128(51),
        label: "Deploy".into(),
        line: DEPLOY.into(),
        description: String::new(),
        input_types: types(),
        created_on: Os::current(),
        updated_at_ms: 1,
        deleted: false,
        chain: None,
        confirm: false,
        minimum_s: None,
        last_run_hash: None,
        linked_to: None,
        remote: None,
    };
    c.last_run_hash = Some(command_hash(&c));
    let f = FakeBackend::seeded();
    f.update(|s| {
        s.projects[0].commands.push(c);
        s.me.input_types = vec![ticket()];
    });
    f
}

fn type_into(h: &mut Harness<'static, App>, field: &str, text: &str) {
    let f = h.get_by_role_and_label(Role::TextInput, field);
    f.focus();
    f.type_text(text);
    h.run_ok();
}

/// Clicks the button `label`; a dialog's, when it shows over a row's of
/// the same name.
fn click(h: &mut Harness<'static, App>, label: &str) {
    let all = h.get_all_by_role_and_label(Role::Button, label);
    all.last().unwrap().click_accesskit();
    h.run_ok();
}

fn edit_deploy(h: &mut Harness<'static, App>) {
    super::super::buttons(h, "Edit")
        .last()
        .unwrap()
        .click_accesskit();
    h.run_ok();
}

fn run_deploy(h: &mut Harness<'static, App>) {
    h.get_by_label("Run Deploy").click_accesskit();
    h.run_ok();
}

fn settings(h: &mut Harness<'static, App>) {
    click(h, "Settings");
    click(h, "Advanced");
}

pub fn all(dir: &Path) {
    shot(dir, "17a-editor-typed-inputs", with_deploy(), edit_deploy);
    shot(dir, "17b-editor-type-menu", with_deploy(), |h| {
        edit_deploy(h);
        h.get_by_label("Type of Day: Date").click_accesskit();
    });
    shot(dir, "17c-run-typed-empty", with_deploy(), run_deploy);
    let misfits = |h: &mut Harness<'static, App>| {
        run_deploy(h);
        type_into(h, "Ticket", "ab-12");
        type_into(h, "Day", "2026-02-30");
        type_into(h, "Copies", "three");
        type_into(h, "Config file", "../secrets.env");
        click(h, "Run Deploy");
    };
    shot(dir, "17d-run-typed-misfits", with_deploy(), misfits);
    let light = with_deploy();
    light.update(|s| s.me.theme = ThemeChoice::Light);
    shot(dir, "17e-run-typed-misfits-light", light, misfits);
    shot(dir, "17f-run-typed-fits", with_deploy(), |h| {
        run_deploy(h);
        type_into(h, "Ticket", "AB-1234");
        type_into(h, "Day", "2026-03-09");
        type_into(h, "Copies", "3");
        type_into(h, "Config file", "config/staging.toml");
        h.get_by_role_and_label(Role::RadioButton, "Dry run: true")
            .click_accesskit();
    });
    let f = FakeBackend::seeded();
    f.update(|s| {
        remote::offered(
            s,
            "./token.sh --days \"$INPUT_DAYS\" --for \"$INPUT_EMAIL\"",
        );
        let all = s.remote_commands.get_mut(&DESKTOP).unwrap();
        all[0].input_types = vec![
            typed("INPUT_DAYS", InputType::builtin("integer")),
            typed("INPUT_EMAIL", InputType::builtin("email")),
        ];
    });
    shot(dir, "17g-run-remote-typed", f, |h| {
        h.get_by_label("Run API token").click_accesskit();
        h.run_ok();
        type_into(h, "Days", "7 days");
        type_into(h, "Email", "ada@example.com");
        click(h, "Run API token");
    });
    shot(dir, "17h-settings-types", with_deploy(), |h| {
        settings(h);
        h.get_by_label("Add a type").scroll_to_me();
    });
    shot(dir, "17i-settings-type-editor", with_deploy(), |h| {
        settings(h);
        click(h, "Edit the type Ticket number");
        h.run_ok();
        type_into(h, "Try a value", "ab-1234");
    });
    let light = with_deploy();
    light.update(|s| s.me.theme = ThemeChoice::Light);
    shot(dir, "17i2-settings-type-editor-light", light, |h| {
        settings(h);
        click(h, "Edit the type Ticket number");
        h.run_ok();
        type_into(h, "Try a value", "QA-0042");
    });
    shot(dir, "17j-settings-type-new-flaws", with_deploy(), |h| {
        settings(h);
        click(h, "Add a type");
        h.run_ok();
        type_into(h, "Name of the type", "ticket number");
        type_into(h, "Pattern", "[A-Z");
        click(h, "Add type");
    });
    shot(dir, "17k-settings-own-types", with_deploy(), |h| {
        settings(h);
        h.get_by_label("The app's own types").click_accesskit();
        h.run_ok();
        h.get_by_label("JSON").scroll_to_me();
    });
    shot(dir, "17l-settings-types-unsaved", with_deploy(), |h| {
        settings(h);
        click(h, "Add a type");
        h.run_ok();
        type_into(h, "Name of the type", "Version tag");
        type_into(h, "Pattern", r"v\d+\.\d+\.\d+");
        type_into(h, "Values that fit", "v2.4.0");
        click(h, "Add type");
        h.get_by_label("Add a type").scroll_to_me();
    });
    let newer = with_deploy();
    newer.update(|s| {
        let c = s.projects[0].commands.last_mut().unwrap();
        c.input_types[1] = typed("INPUT_DAY", InputType::builtin("phase_of_the_moon"));
        c.last_run_hash = Some(command_hash(c));
    });
    shot(dir, "17m-run-type-not-known", newer, run_deploy);
}
