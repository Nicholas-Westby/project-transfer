//! What the tests of typed inputs share: a command whose inputs have
//! types, and the few moves a run sheet takes.

use super::FakeBackend;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::commands::command_hash;
use project_transfer::input_types::{CustomType, InputType, TypedInput};
use project_transfer::model::{Command, Os};
use project_transfer::ui::App;
use std::sync::Arc;
use uuid::Uuid;

pub fn typed(var: &str, id: &str) -> TypedInput {
    TypedInput {
        var: var.into(),
        kind: InputType::builtin(id),
    }
}

/// A type as its user might make it in Settings: AB-1234.
pub fn ticket() -> CustomType {
    CustomType {
        id: Uuid::from_u128(900),
        name: "Ticket number".into(),
        pattern: r"[A-Z]{2}-\d{4}".into(),
        ignore_case: false,
        several_lines: false,
        allow_empty: false,
        valid: vec!["AB-1234".into()],
        invalid: vec!["ab-1234".into()],
    }
}

/// The seed with a Release command running `line`, its inputs held to
/// `types`. It ran here before in this text, so it needs no check.
pub fn with_release(line: &str, types: Vec<TypedInput>) -> (Arc<FakeBackend>, Command) {
    let mut c = Command {
        id: Uuid::from_u128(50),
        label: "Release".into(),
        line: line.into(),
        description: String::new(),
        input_types: types,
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
    let fake = FakeBackend::seeded();
    fake.update(|s| s.projects[0].commands.push(c.clone()));
    (fake, c)
}

pub fn type_into(h: &mut Harness<'static, App>, field: &str, text: &str) {
    let f = h.get_by_role_and_label(Role::TextInput, field);
    f.focus();
    f.type_text(text);
    h.run();
}

/// The sheet's own button, drawn after anything with the same name.
pub fn click_last_button(h: &mut Harness<'static, App>, label: &str) {
    h.get_all_by_role_and_label(Role::Button, label)
        .last()
        .unwrap()
        .click();
    h.run();
}

/// Takes the last `letters` away from the box that has the keyboard.
pub fn rub_out(h: &mut Harness<'static, App>, letters: usize) {
    for _ in 0..letters {
        h.key_press(egui::Key::Backspace);
        h.run();
    }
}

pub fn open_run(h: &mut Harness<'static, App>) {
    h.get_by_label("Run Release").click();
    h.run();
}
