//! The fields that add a pattern: what Save waits for while a rule is
//! half typed.

use super::chains::click;
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::ignore_rules::Conditional;
use project_transfer::ui::App;
use std::sync::Arc;

type Window = Harness<'static, App>;

const CONDITION: &str = "Only alongside, file name pattern";
const HALF: &str = "Fill in both fields to add this rule, or remove the condition.";

fn ignore_list() -> (Arc<FakeBackend>, Window) {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Settings");
    (fake, h)
}

fn types(h: &mut Window, field: &str, text: &str) {
    let f = h.get_by_role_and_label(Role::TextInput, field);
    f.focus();
    f.type_text(text);
    h.run_ok();
}

fn off(h: &Window, button: &str) -> bool {
    let b = h.get_by_role_and_label(Role::Button, button);
    b.accesskit_node().is_disabled()
}

#[test]
fn a_condition_with_nothing_typed_does_not_hold_up_saving() {
    let (fake, mut h) = ignore_list();
    click(&mut h, "Add condition");
    assert!(h.query_by_label(HALF).is_none());
    assert!(!off(&h, "Save settings"));
    click(&mut h, "Save settings");
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
}

#[test]
fn half_a_rule_says_what_it_waits_for_and_holds_up_saving() {
    let (fake, mut h) = ignore_list();
    click(&mut h, "Add condition");
    types(&mut h, CONDITION, "*.csproj");
    h.get_by_label(HALF);
    assert!(off(&h, "Save settings"));
    types(&mut h, "New pattern", "bin/");
    assert!(h.query_by_label(HALF).is_none());
    click(&mut h, "Save settings");
    let want = [Conditional::new("bin/", "*.csproj")];
    assert!(
        matches!(fake.actions().as_slice(), [Action::SetIgnores { conditional, .. }] if conditional == &want),
        "{:?}",
        fake.actions()
    );
}
