//! Editing longer chains and choosing from a large project.

use super::chains::{click, enter};
use crate::ui_support::a11y::focused_name;
use crate::ui_support::chains::{with_plain, with_release};
use crate::ui_support::remote::{DEPS, HOOKS};
use crate::ui_support::{FakeBackend, NoPicker, SMALLEST, build, ui_harness};
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use uuid::Uuid;

#[test]
fn a_pointer_can_build_reorder_and_save_a_nested_chain() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    let mut point = |label: &str| {
        h.get_all_by_label(label)
            .last()
            .unwrap_or_else(|| panic!("missing {label}"))
            .click();
        h.run_ok();
    };
    point("Add command");
    point("Chain");
    point("+ Add group for the chain");
    point("+ Add group for group 1");
    point("+ Add step for group 1.1");
    point("Install git hooks");
    point("+ Add step for group 1.1");
    point("Fetch dependencies");
    point("Move up step 1.1.2");
    enter(&mut h, "Chain name", "Prepare");
    h.get_by_label("Add chain").click();
    h.run_ok();
    let actions = fake.actions();
    let [Action::SaveChain(edit)] = &actions[..] else {
        panic!("{actions:?}")
    };
    let saved: Vec<_> = edit
        .steps
        .numbered()
        .into_iter()
        .map(|(n, s)| (n, s.command.clone()))
        .collect();
    let want = [
        ("1.1.1".into(), DEPS.into()),
        ("1.1.2".into(), HOOKS.into()),
    ];
    assert_eq!(saved, want);
}

#[test]
fn a_problem_stays_next_to_save_even_with_the_step_out_of_sight() {
    let fake = FakeBackend::seeded();
    fake.update(|s| with_release(s, &[]));
    let mut h = build(fake, Box::new(NoPicker), SMALLEST, 1.0, false);
    click(&mut h, "Edit Release");
    click(&mut h, "+ Add group for group 2");
    h.get_by_role_and_label(Role::TextInput, "Chain name")
        .focus();
    h.run_ok();
    let save = h.get_by_label("Save chain");
    assert!(save.accesskit_node().is_disabled());
    let why = h
        .get_by_label("Add a step to group 2.4, or remove it.")
        .rect();
    assert!(why.right() < save.rect().left() && why.bottom() < SMALLEST[1]);
    assert!((why.center().y - save.rect().center().y).abs() < 3.0);
}

#[test]
fn a_long_command_picker_scrolls_to_the_choice_in_a_small_window() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        with_plain(s);
        let commands = &mut s.projects[0].commands;
        let mut extra = commands[1].clone();
        for i in 1..=40 {
            extra.label = format!("Extra command {i}");
            extra.id = Uuid::from_u128(10_000 + i);
            commands.insert(1, extra.clone());
        }
    });
    let mut h = build(fake, Box::new(NoPicker), SMALLEST, 1.0, false);
    click(&mut h, "Edit Prepare workspace");
    let opener = "Install git hooks for step 1";
    h.get_by_label(opener).focus();
    h.run_ok();
    h.key_press(egui::Key::Enter);
    h.run_ok();
    // So many come with a field that finds one.
    let field = "Search commands for step 1";
    assert_eq!(focused_name(&h), field);
    let field = h.get_by_role_and_label(Role::TextInput, field).rect();
    let item = h
        .get_by_role_and_label(Role::MenuItemRadio, "Install git hooks")
        .rect();
    assert!(
        item.top() >= field.bottom() && item.bottom() <= SMALLEST[1],
        "selected item {item:?}"
    );
    h.key_press(egui::Key::Enter);
    h.run_ok();
    assert_eq!(focused_name(&h), opener);
}

#[test]
fn moving_a_step_and_changing_its_repeat_rule_keeps_its_edits() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        with_plain(s);
    });
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Edit Prepare workspace");
    enter(&mut h, "Times for step 2", "2.5");
    enter(&mut h, "Seconds apart for step 2", "7");
    click(&mut h, "Move up step 2");
    let times = h.get_by_role_and_label(Role::TextInput, "Times for step 1");
    assert_eq!(times.accesskit_node().value().as_deref(), Some("2.5"));
    assert!(h.get_by_label("Save chain").accesskit_node().is_disabled());
    enter(&mut h, "Times for step 1", "6");
    click(&mut h, "Until it passes for step 1");
    click(&mut h, "Several times");
    click(&mut h, "Save chain");
    let actions = fake.actions();
    let [Action::SaveChain(edit)] = &actions[..] else {
        panic!("{actions:?}")
    };
    let r = edit.steps.steps[0].repeat().unwrap();
    assert_eq!((r.times, r.wait_s), (6, 7));
}
