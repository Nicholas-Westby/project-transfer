//! Groups inside groups in the Organize sheet: what puts one into another
//! and out again, and what moves it among the ones beside it.

use super::chains::{click, enter};
use super::compact::H;
use super::organize::names;
use crate::ui_support::a11y::{focused_name, name};
use crate::ui_support::nested::nested;
use crate::ui_support::remote::{HOOKS, PULLS};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::model::groups::{CommandOrder, Row};
use project_transfer::model::outline::full_name;
use std::sync::Arc;

fn sheet() -> (Arc<FakeBackend>, H) {
    let fake = FakeBackend::seeded();
    fake.update(nested);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Organize");
    (fake, h)
}

fn press(h: &mut H, key: Key) {
    h.key_press(key);
    h.run_ok();
}

/// What the open menu lists.
fn listed(h: &H) -> Vec<String> {
    let items = h.query_all_by_role(Role::MenuItemRadio);
    items.map(|n| name(&n)).collect()
}

fn saved(fake: &FakeBackend) -> CommandOrder {
    match &fake.actions()[..] {
        [Action::OrderCommands(_, order)] => order.clone(),
        other => panic!("{other:?}"),
    }
}

fn paths(order: &CommandOrder) -> Vec<String> {
    let all = 0..order.groups.len();
    all.map(|at| full_name(&order.groups, at)).collect()
}

#[test]
fn a_group_goes_into_another_one_and_out_again() {
    let (fake, mut h) = sheet();
    assert_eq!(names(&h), ["Build", "Release", "Checks", "Daily"]);
    click(&mut h, "Move to… for group 1.1");
    // Not into itself or into what is in it.
    assert_eq!(listed(&h), ["Top level", "Build", "Daily"]);
    click(&mut h, "Daily");
    assert_eq!(names(&h), ["Build", "Daily", "Release", "Checks"]);
    click(&mut h, "Move to… for group 2.1.1");
    click(&mut h, "Top level");
    assert_eq!(names(&h), ["Build", "Daily", "Release", "Checks"]);
    click(&mut h, "Save order");
    let order = saved(&fake);
    assert_eq!(
        paths(&order),
        ["Build", "Daily", "Daily > Release", "Checks"]
    );
    // With what was in it.
    assert_eq!(order.groups[3].rows, [Row::Here(PULLS)]);
}

/// The menu of a command names each group with the ones around it.
#[test]
fn a_command_goes_into_a_group_in_another() {
    let (fake, mut h) = sheet();
    click(&mut h, "Move to… for Install git hooks");
    let all = [
        "Build",
        "Build > Release",
        "Build > Release > Checks",
        "Daily",
        "Ungrouped",
    ];
    assert_eq!(listed(&h), all);
    click(&mut h, "Build > Release > Checks");
    click(&mut h, "Save order");
    let rows = &saved(&fake).groups[2].rows;
    assert_eq!(rows, &[Row::Here(PULLS), Row::Here(HOOKS)]);
}

/// Up and down go past the groups beside it, each with all that is in it,
/// and the keyboard goes along.
#[test]
fn a_group_moves_among_the_ones_beside_it() {
    let (_, mut h) = sheet();
    h.get_by_label("Move group 1 down").focus();
    h.run_ok();
    press(&mut h, Key::Enter);
    assert_eq!(names(&h), ["Daily", "Build", "Release", "Checks"]);
    assert_eq!(focused_name(&h), "Move group 2 up");
    press(&mut h, Key::Enter);
    assert_eq!(names(&h), ["Build", "Release", "Checks", "Daily"]);
    // It has none beside it.
    for way in ["up", "down"] {
        let name = format!("Move group 1.1 {way}");
        let button = h.get_by_label(&name);
        assert!(button.accesskit_node().is_disabled(), "{way}");
    }
}

/// What was in it goes where it was.
#[test]
fn a_group_that_is_removed_leaves_what_is_in_it() {
    let (fake, mut h) = sheet();
    click(&mut h, "Remove group 1.1");
    assert_eq!(names(&h), ["Build", "Checks", "Daily"]);
    click(&mut h, "Remove group 1");
    click(&mut h, "Save order");
    let order = saved(&fake);
    assert_eq!(paths(&order), ["Checks", "Daily"]);
    assert!(order.loose.contains(&Row::Here(HOOKS)));
}

/// By keyboard alone, as every other menu of the sheet.
#[test]
fn the_keyboard_stays_on_the_button_that_puts_a_group_into_another() {
    let (_, mut h) = sheet();
    h.get_by_label("Move to… for group 2").focus();
    h.run_ok();
    // The menu begins on where the group is.
    for key in [Key::Enter, Key::ArrowDown, Key::Enter] {
        press(&mut h, key);
    }
    assert_eq!(names(&h), ["Build", "Release", "Checks", "Daily"]);
    assert_eq!(focused_name(&h), "Move to… for group 1.2");
}

/// Two in one place would read the same.
#[test]
fn groups_in_one_place_need_different_names() {
    let (_, mut h) = sheet();
    enter(&mut h, "Name of group 2", "Release");
    let save = |h: &H| h.get_by_label("Save order").accesskit_node().is_disabled();
    assert!(!save(&h), "Build has the other one");
    let taken = "Give groups in the same place different names. Ungrouped is reserved.";
    enter(&mut h, "Name of group 2", "build");
    assert!(save(&h));
    // Said at both that have it.
    assert_eq!(h.query_all_by_label(taken).count(), 2);
    // A name that is too long is told so, not cut short without a word.
    let long = "c".repeat(61);
    enter(&mut h, "Name of group 2", &long);
    assert!(save(&h) && h.query_by_label(taken).is_none());
    let visible = "Use 1 to 60 visible characters for a group name.";
    let field = h.get_by_label("Name of group 2").accesskit_node();
    assert_eq!(field.value().as_deref(), Some(long.as_str()));
    assert!(h.query_by_label(visible).is_some());
    enter(&mut h, "Name of group 2", &long[1..]);
    assert!(!save(&h) && h.query_by_label(visible).is_none());
    enter(&mut h, "New group name", &long);
    assert!(h.query_by_label(visible).is_some());
}
