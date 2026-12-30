//! Organize by keyboard: what moves a row or a group stays at hand, and
//! what goes away hands the keyboard on.

use super::chains::{click, enter};
use super::compact::H;
use super::organize::{group, names};
use crate::ui_support::{FakeBackend, a11y::focused_name, a11y::name, ui_harness};
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use project_transfer::model::groups::Row;
use std::sync::Arc;
use uuid::Uuid;

const FIRST: Row = Row::Here(Uuid::from_u128(901));

/// The sheet over four commands, `First` in a group between two empty ones
/// and the others in none.
fn sheet() -> (Arc<FakeBackend>, H) {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let project = &mut s.projects[0];
        let model = project.commands[0].clone();
        project.commands = ["First", "Second", "Third", "Fourth"]
            .iter()
            .zip(901..)
            .map(|(label, id)| {
                let mut c = model.clone();
                (c.id, c.label) = (Uuid::from_u128(id), (*label).into());
                c
            })
            .collect();
        let order = s.me.command_order.entry(project.id).or_default();
        order.groups = vec![
            group("Before", 0, &[]),
            group("Among", 1, &[FIRST]),
            group("After", 2, &[]),
        ];
    });
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Organize");
    (fake, h)
}

/// The commands from the top down, whatever group they are in.
fn rows(h: &H) -> Vec<String> {
    h.query_all_by_role(Role::Button)
        .filter_map(|n| Some(name(&n).strip_prefix("Move to… for ")?.to_string()))
        .filter(|of| !of.starts_with("group "))
        .collect()
}

fn on(h: &mut H, control: &str) {
    h.get_by_label(control).focus();
    h.run_ok();
}

fn press(h: &mut H, key: Key) {
    h.key_press(key);
    h.run_ok();
}

/// With the keyboard left where the row was, Enter again would move the
/// row that came there, and so undo the first move.
#[test]
fn a_row_moves_on_by_the_same_key() {
    let (_, mut h) = sheet();
    on(&mut h, "Move Second down");
    let steps = [
        (["First", "Third", "Second", "Fourth"], "Move Second down"),
        // It can go no further, so its other button is next.
        (["First", "Third", "Fourth", "Second"], "Move Second up"),
        (["First", "Third", "Second", "Fourth"], "Move Second up"),
    ];
    for (order, next) in steps {
        press(&mut h, Key::Enter);
        assert_eq!(rows(&h), order);
        assert_eq!(focused_name(&h), next);
    }
}

#[test]
fn a_group_moves_on_by_the_same_key() {
    let (_, mut h) = sheet();
    on(&mut h, "Move group 1 down");
    let steps = [
        (["Among", "Before", "After"], "Move group 2 down"),
        (["Among", "After", "Before"], "Move group 3 up"),
        (["Among", "Before", "After"], "Move group 2 up"),
    ];
    for (order, next) in steps {
        press(&mut h, Key::Enter);
        assert_eq!(names(&h), order);
        assert_eq!(focused_name(&h), next);
    }
}

#[test]
fn a_group_that_is_removed_leaves_the_keyboard_beside_it() {
    let (_, mut h) = sheet();
    on(&mut h, "Remove group 2");
    let steps = [
        (&["Before", "After"][..], "Remove group 2"),
        (&["Before"], "Remove group 1"),
        (&[], "New group name"),
    ];
    for (left, next) in steps {
        press(&mut h, Key::Enter);
        assert_eq!(names(&h), left);
        assert_eq!(focused_name(&h), next);
    }
}

/// Sorting many commands into groups goes on with the next one.
#[test]
fn a_row_given_another_group_leaves_the_keyboard_on_the_one_beside_it() {
    let (_, mut h) = sheet();
    // The menu begins on the group a row is in, and has them in the order
    // of the sheet, Ungrouped last.
    for (row, keys, next) in [
        ("Third", &[Key::ArrowUp][..], "Move to… for Fourth"),
        ("Fourth", &[Key::ArrowUp], "Move to… for Second"),
        // The only one of its group: there is none beside it.
        ("First", &[Key::ArrowDown; 2], "Move to… for First"),
    ] {
        on(&mut h, &format!("Move to… for {row}"));
        press(&mut h, Key::Enter);
        for key in keys {
            press(&mut h, *key);
        }
        press(&mut h, Key::Enter);
        assert_eq!(focused_name(&h), next, "{row}");
    }
    assert_eq!(rows(&h), ["Third", "Fourth", "Second", "First"]);
}

/// Its button goes with the words over the list.
#[test]
fn discarding_edits_leaves_the_keyboard_at_the_start_of_the_sheet() {
    let (fake, mut h) = sheet();
    click(&mut h, "Move Second down");
    fake.update(|s| {
        let order = s.me.command_order.entry(s.projects[0].id).or_default();
        order.groups.remove(0);
    });
    h.run_ok();
    on(&mut h, "Discard edits");
    press(&mut h, Key::Enter);
    assert!(h.query_by_label("Discard edits").is_none());
    assert_eq!(names(&h), ["Among", "After"]);
    assert_eq!(focused_name(&h), "Manual order");
    // And a name typed there is still a new group's.
    enter(&mut h, "New group name", "Later");
    press(&mut h, Key::Enter);
    assert_eq!(names(&h), ["Among", "After", "Later"]);
}
