//! Inputs that must have an answer: ticked in a command's editor, missing
//! in the run sheet after Run, and as a paired computer proposes one.
//! `UI_SHOTS_ONLY=17r` renders only these.

use super::{FakeBackend, shot, shot_at};
use crate::ui_support::proposals::change_one;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::commands::command_hash;
use project_transfer::input_types::{InputType, TypedInput};
use project_transfer::model::{Command, Os, TextSize, ThemeChoice};
use project_transfer::proposals::What;
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;

type Window = Harness<'static, App>;

const LINE: &str = "./publish.sh --notes \"$INPUT_NOTES\" --reviewer \"$INPUT_REVIEWER\" \
                    --copies \"$INPUT_COPIES\" --draft \"$INPUT_DRAFT\" \
                    --shots \"$INPUT_SHOTS\"";

fn typed(var: &str, kind: InputType) -> TypedInput {
    TypedInput {
        var: var.into(),
        kind,
    }
}

/// The seed with a Publish command: two of its inputs are required by
/// their tick, two by their type, and one may be left empty.
fn with_publish() -> Arc<FakeBackend> {
    let mut c = Command {
        id: uuid::Uuid::from_u128(52),
        label: "Publish".into(),
        line: LINE.into(),
        description: String::new(),
        input_types: vec![
            typed("INPUT_NOTES", InputType::builtin("text").required()),
            typed("INPUT_COPIES", InputType::builtin("integer")),
            typed("INPUT_DRAFT", InputType::builtin("boolean")),
            typed("INPUT_SHOTS", InputType::builtin("files").required()),
        ],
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
    f.update(|s| s.projects[0].commands.push(c));
    f
}

fn light() -> Arc<FakeBackend> {
    let f = with_publish();
    f.update(|s| s.me.theme = ThemeChoice::Light);
    f
}

fn edit(h: &mut Window) {
    super::super::buttons(h, "Edit")
        .last()
        .unwrap()
        .click_accesskit();
    h.run_ok();
    h.get_by_role_and_label(Role::CheckBox, "Required, Shots")
        .scroll_to_me();
}

fn run_empty(h: &mut Window) {
    for _ in 0..2 {
        let all = h.get_all_by_role_and_label(Role::Button, "Run Publish");
        all.last().unwrap().click_accesskit();
        h.run_ok();
    }
}

pub fn all(dir: &Path) {
    let tall = [1100.0, 1040.0];
    shot_at(dir, "17r-editor-required", with_publish(), tall, edit);
    shot_at(dir, "17r-editor-required-light", light(), tall, edit);
    // As the smallest window has it at 200 percent.
    let small = [450.0, 300.0];
    shot_at(dir, "17r-editor-required-450x300", light(), small, edit);
    shot_at(dir, "17r-run-required", with_publish(), tall, run_empty);
    let large = light();
    large.update(|s| s.me.text_size = TextSize(150));
    shot_at(dir, "17r-run-required-light-150", large, tall, run_empty);
    // A change to nothing but that: the text stays as it is.
    let f = FakeBackend::seeded();
    f.update(|s| {
        change_one(s);
        let c = s.projects[0].commands.last_mut().unwrap();
        c.input_types = Vec::new();
        let What::Change(change) = &mut s.proposals[0].items[0].what else {
            unreachable!()
        };
        (change.label, change.line) = (None, None);
        change.types = vec![typed("INPUT_ENV", InputType::builtin("text").required())];
    });
    shot(dir, "17r-proposal-required", f, |h| {
        h.run_steps(5);
        h.run_ok();
    });
}
