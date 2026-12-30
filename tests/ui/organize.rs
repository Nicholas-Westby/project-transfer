use super::chains::{click, enter};
use super::compact::H;
use super::compact_reveal::click_at;
use super::proposals_race::timed;
use crate::ui_support::{
    FakeBackend,
    a11y::{focused_name, name},
    remote::{DEPS, HOOKS},
    ui_harness,
};
use egui::accesskit::Role;
use egui::{Key, Rect, pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::model::groups::{CommandOrder, Group, Row};
use std::sync::Arc;

const CHANGED: &str = "A program changed this order while you were editing it. Save order \
                       replaces its changes with yours. Discard edits shows the new order.";

/// The sheet, open over a project with `groups` empty groups, in a window
/// too low for more than a few.
fn sheet(groups: usize) -> (Arc<FakeBackend>, H) {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let order = s.me.command_order.entry(s.projects[0].id).or_default();
        order.groups = (0..groups)
            .map(|n| group(&format!("Kept {n}"), n, &[]))
            .collect();
    });
    let mut h = timed(&fake);
    h.set_size(vec2(1100.0, 520.0));
    h.run_steps(6);
    click(&mut h, "Organize");
    (fake, h)
}

pub(super) fn group(name: &str, color: usize, rows: &[Row]) -> Group {
    Group {
        name: name.into(),
        color,
        rows: rows.to_vec(),
        ..Group::default()
    }
}

/// What a program's `POST /v1/groups` leaves: `Release`, before the other
/// groups.
fn program(fake: &FakeBackend) {
    fake.update(|s| {
        let order = s.me.command_order.entry(s.projects[0].id).or_default();
        order
            .groups
            .insert(0, group("Release", 9, &[Row::Here(HOOKS)]));
        order.loose = vec![Row::Here(DEPS)];
    });
}

/// What each group is called in the sheet.
pub(super) fn names(h: &H) -> Vec<String> {
    h.query_all_by_role(Role::TextInput)
        .filter(|n| name(n).starts_with("Name of group"))
        .map(|n| n.accesskit_node().value().unwrap_or_default())
        .collect()
}

fn saved(fake: &FakeBackend) -> CommandOrder {
    match &fake.actions()[..] {
        [Action::OrderCommands(_, order)] => order.clone(),
        other => panic!("{other:?}"),
    }
}

fn button(h: &H, name: &str) -> Rect {
    h.get_by_role_and_label(Role::Button, name).rect()
}

#[test]
fn groups_and_the_manual_order_survive_an_alphabetical_view() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Organize");
    click(&mut h, "Move Fetch dependencies up");
    enter(&mut h, "New group name", "Frequent commands");
    click(&mut h, "Add group");
    click(&mut h, "Move to… for Fetch dependencies");
    click(&mut h, "Frequent commands");
    click(&mut h, "Name (A–Z)");
    click(&mut h, "Save order");
    let actions = fake.actions();
    let [Action::OrderCommands(id, order)] = &actions[..] else {
        panic!("{actions:?}")
    };
    assert!(order.alphabetical);
    assert_eq!(order.groups[0].rows, [Row::Here(DEPS)]);
    assert_eq!(order.loose, [Row::Here(HOOKS)]);
    fake.update(|s| {
        s.me.command_order.insert(*id, order.clone());
    });
    h.run_ok();
    h.get_by_label("1 · Frequent commands");
    click(&mut h, "Organize");
    click(&mut h, "Remove group 1");
    click(&mut h, "Manual order");
    click(&mut h, "Save order");
    let actions = fake.actions();
    let Action::OrderCommands(_, order) = &actions[1] else {
        panic!()
    };
    assert!(order.groups.is_empty());
    assert_eq!(order.loose, [Row::Here(HOOKS), Row::Here(DEPS)]);
}

/// As a program names it, and as the page's own headings do.
#[test]
fn a_new_group_can_be_added_by_the_way_to_it() {
    let (fake, mut h) = sheet(1);
    enter(&mut h, "New group name", "Kept 0 > Later");
    h.key_press(Key::Enter);
    h.run_ok();
    assert_eq!(names(&h), ["Kept 0", "Later"]);
    enter(&mut h, "New group name", "kept 0>LATER");
    assert!(h.query_by_label_contains("different names").is_some());
    enter(&mut h, "New group name", "a > b > c > d > e > f");
    assert!(h.query_by_label_contains("5 levels deep").is_some());
    // Its text is chosen already.
    enter(&mut h, "New group name", " ");
    click(&mut h, "Save order");
    let order = saved(&fake);
    let deep: Vec<_> = order
        .groups
        .iter()
        .map(|g| (&g.name[..], g.depth))
        .collect();
    assert_eq!(deep, [("Kept 0", 0), ("Later", 1)]);
}

/// Save order would put back what the program moved.
#[test]
fn a_programs_change_shows_at_once_where_nothing_was_edited() {
    let (fake, mut h) = sheet(1);
    enter(&mut h, "New group name", "Later");
    program(&fake);
    h.run_ok();
    assert_eq!(names(&h), ["Release", "Kept 0"]);
    assert!(h.query_by_label(CHANGED).is_none());
    // What was typed for a group that isn't there yet stays.
    click(&mut h, "Add group");
    click(&mut h, "Save order");
    let order = saved(&fake);
    let names: Vec<_> = order.groups.iter().map(|g| &g.name[..]).collect();
    assert_eq!(names, ["Release", "Kept 0", "Later"]);
    assert_eq!(order.groups[0].rows, [Row::Here(HOOKS)]);
}

#[test]
fn an_edited_order_says_that_a_program_changed_it_meanwhile() {
    for discard in [false, true] {
        // More groups than fit: it says so wherever the list is.
        let (fake, mut h) = sheet(8);
        click(&mut h, "Move Fetch dependencies up");
        assert!(h.query_by_label(CHANGED).is_none());
        program(&fake);
        h.run_ok();
        let note = h.get_by_label(CHANGED).rect();
        assert!(note.top() > 0.0, "{note:?}");
        assert!(note.bottom() < button(&h, "Save order").top(), "{note:?}");
        assert_eq!(names(&h).len(), 8);
        if discard {
            click(&mut h, "Discard edits");
            assert!(h.query_by_label(CHANGED).is_none());
            assert_eq!(names(&h)[0], "Release");
        }
        assert!(button(&h, "Save order").bottom() < 520.0);
        click(&mut h, "Save order");
        let order = saved(&fake);
        let kept = order.groups.iter().any(|g| g.name == "Release");
        assert_eq!(kept, discard, "{order:?}");
    }
}

#[test]
fn a_click_beside_the_sheet_keeps_an_edited_order() {
    let beside = pos2(1080.0, 260.0);
    let open = |h: &H| h.query_by_label("Save order").is_some();
    let (_fake, mut h) = sheet(2);
    click_at(&mut h, beside);
    h.run_ok();
    assert!(!open(&h), "nothing edited yet");
    click(&mut h, "Organize");
    click(&mut h, "Move Fetch dependencies up");
    click_at(&mut h, beside);
    h.key_press(Key::Escape);
    h.run_ok();
    assert!(open(&h), "the new order stays");
    click(&mut h, "Cancel");
    assert!(!open(&h));
    click(&mut h, "Organize");
    enter(&mut h, "New group name", "Release");
    click_at(&mut h, beside);
    h.run_ok();
    assert!(open(&h), "the typed name stays");
}

/// It goes after the others, past what shows of a long list.
#[test]
fn a_new_group_comes_into_view_and_its_name_takes_the_keyboard() {
    for by_key in [false, true] {
        let (_, mut h) = sheet(8);
        enter(&mut h, "New group name", "Later");
        match by_key {
            true => h.key_press(Key::Enter),
            false => {
                let on = button(&h, "Add group").center();
                click_at(&mut h, on);
            }
        }
        h.run_steps(4);
        assert_eq!(focused_name(&h), "Name of group 9", "by key: {by_key}");
        assert_eq!(names(&h)[8], "Later");
        let card = button(&h, "Remove group 9");
        let (title, save) = (
            h.get_by_role_and_label(Role::Heading, "Organize commands")
                .rect(),
            button(&h, "Save order"),
        );
        assert!(card.top() > title.bottom(), "{card:?} over {title:?}");
        let empty = h.get_all_by_label("No commands in this group.").last();
        let empty = empty.unwrap().rect();
        assert!(empty.bottom() < save.top(), "{empty:?} under {save:?}");
        // Enter once more changes nothing, and the keyboard stays.
        h.key_press(Key::Enter);
        h.run_steps(2);
        assert_eq!(focused_name(&h), "Name of group 9");
        assert_eq!(names(&h).len(), 9);
    }
}

/// The list moves under the pointer, and the second click of a double
/// click would remove a group there or move it.
#[test]
fn a_second_click_on_add_group_changes_nothing_in_the_list() {
    let mut under = 0;
    for height in (440..=560).step_by(12) {
        let (_, mut h) = sheet(8);
        h.set_size(vec2(1100.0, height as f32));
        h.run_steps(4);
        enter(&mut h, "New group name", "Later");
        // Its right half, under which each group has its Remove button.
        let on = button(&h, "Add group").right_center() - vec2(12.0, 0.0);
        click_at(&mut h, on);
        h.step();
        let there = |h: &H| {
            let mut buttons = h.query_all_by_role(Role::Button);
            buttons.any(|b| b.rect().contains(on))
        };
        // Else a gap between two groups came there.
        if !there(&h) {
            continue;
        }
        under += 1;
        let before = names(&h);
        assert_eq!(before.len(), 9);
        click_at(&mut h, on);
        h.run_steps(4);
        assert_eq!(names(&h), before, "{height}");
    }
    assert!(under > 2, "{under}");
}
