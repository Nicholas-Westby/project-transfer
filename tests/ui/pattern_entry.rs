//! The fields that add a pattern: what Enter adds, what Save waits for and
//! where the keyboard goes.

use super::chains::click;
use crate::ui_support::a11y::focused_name;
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
    click(&mut h, "Ignore list");
    (fake, h)
}

/// `text` typed and Enter pressed in one frame, as when pasting and
/// pressing Enter at once; the harness's own helpers give each event a
/// frame of its own.
fn typed_and_entered(h: &mut Window, text: &str) {
    let enter = |pressed| egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Default::default(),
    };
    let typed = egui::Event::Text(text.into());
    h.input_mut()
        .events
        .extend([typed, enter(true), enter(false)]);
    h.step();
    h.run_ok();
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
fn what_is_typed_and_entered_at_once_is_checked_and_then_added() {
    for field in ["New pattern", "New always include pattern"] {
        let (_, mut h) = ignore_list();
        h.get_by_role_and_label(Role::TextInput, field).focus();
        h.run_ok();
        typed_and_entered(&mut h, "*.bak");
        h.get_by_label("Remove *.bak");
        assert_eq!(focused_name(&h), field, "ready for the next one");
        // A good start lets no bad end through.
        types(&mut h, field, "*.t");
        typed_and_entered(&mut h, "{mp");
        h.get_by_label_contains("This pattern can't be used: unclosed");
        assert!(h.query_by_label("Remove *.t{mp").is_none(), "{field}");
        let kept = h.get_by_role_and_label(Role::TextInput, field);
        assert_eq!(kept.accesskit_node().value().as_deref(), Some("*.t{mp"));
    }
}

#[test]
fn taking_a_condition_off_leaves_the_keyboard_in_the_pattern_field() {
    let (_, mut h) = ignore_list();
    for by_keyboard in [true, false] {
        for (button, then) in [
            ("Add condition", CONDITION),
            ("Remove condition", "New pattern"),
        ] {
            if by_keyboard {
                h.get_by_role_and_label(Role::Button, button).focus();
                h.run_ok();
                h.key_press(egui::Key::Enter);
                h.run_ok();
            } else {
                click(&mut h, button);
            }
            h.run_ok();
            assert_eq!(focused_name(&h), then, "after {button}");
        }
        assert!(h.query_by_label(CONDITION).is_none());
    }
}

#[test]
fn a_condition_with_nothing_typed_does_not_hold_up_saving() {
    let (fake, mut h) = ignore_list();
    click(&mut h, "Add condition");
    assert!(h.query_by_label(HALF).is_none());
    assert!(!off(&h, "Save settings"));
    click(&mut h, "General");
    assert!(h.query_by_label_contains("Finish or clear").is_none());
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
