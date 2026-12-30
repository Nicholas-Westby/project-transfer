//! Groups of projects inside groups: what the list and Home show of them,
//! folding one, and moving projects and groups about.

use super::project_groups::{FIRST, H, SECOND, click, in_list, open, save};
use crate::ui_support::a11y::{focused_name, name};
use crate::ui_support::nested::{group, project_groups};
use crate::ui_support::{FakeBackend, NoPicker, SMALLEST, build, home};
use egui::accesskit::{Role, Toggled};
use egui::{Key, Modifiers, Rect, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::model::project_groups::GroupEdit;
use project_transfer::ui::Backend;
use std::sync::Arc;

/// The projects that `project_groups` makes show, top down, by their group.
const CLIENTS: [&str; 2] = ["bakery-site", "florist-shop"];
const OLD: &str = "old-florist";
const TOOL: &str = "deploy-kit";

fn nested() -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(project_groups);
    f
}

/// Where the list has `name`, a row or a heading.
fn place(h: &H, name: &str) -> Rect {
    let all = h.get_all_by_role(Role::Button);
    let mut all = all.filter(|n| n.rect().right() < 260.);
    let found = all.find(|n| self::name(n).starts_with(name));
    found.unwrap_or_else(|| panic!("no {name}")).rect()
}

fn last(f: &FakeBackend) -> GroupEdit {
    match f.actions().pop() {
        Some(Action::GroupProjects(edit)) => edit,
        other => panic!("{other:?}"),
    }
}

/// The heading of a group in the list, by what is said of it.
fn heading<'a>(h: &'a H, says: &'a str) -> egui_kittest::Node<'a> {
    let mut all = h.get_all_by_role_and_label(Role::Button, says);
    all.find(|n| n.rect().right() < 260.).expect("its heading")
}

#[test]
fn the_list_shows_the_groups_in_a_group_under_headings() {
    let f = nested();
    let h = open(&f);
    let rows = [
        FIRST, SECOND, "Clients", CLIENTS[0], CLIENTS[1], "Old", OLD, "Tools", TOOL,
    ];
    let at: Vec<Rect> = rows.iter().map(|name| place(&h, name)).collect();
    for (over, under) in at.iter().zip(&at[1..]) {
        assert!(over.bottom() <= under.top(), "{over:?} {under:?}");
    }
    // Each level is set in, and no row is as wide as the one around it.
    assert!(at[0].left() < at[3].left() && at[3].left() < at[6].left());
    assert_eq!(at[3].left(), at[8].left());
    assert!(!in_list(&h, "recipes"), "that one is in Home");
    heading(&h, "Clients, 3 projects");
    heading(&h, "Old, 1 project");
}

#[test]
fn a_heading_folds_its_group_and_what_is_in_that() {
    let f = nested();
    let mut h = open(&f);
    heading(&h, "Clients, 3 projects").focus();
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
    assert_eq!(last(&f), GroupEdit::Fold(group(2), true));
    for name in [CLIENTS[0], OLD] {
        assert!(!in_list(&h, name), "{name}");
    }
    assert!(in_list(&h, TOOL) && in_list(&h, FIRST));
    // The keyboard is where it was, also once the settings have it.
    save(&f, &mut h);
    assert_eq!(focused_name(&h), "Clients, 3 projects");
    let node = heading(&h, "Clients, 3 projects");
    assert_eq!(node.accesskit_node().data().is_expanded(), Some(false));
    h.key_press(Key::Space);
    h.run_ok();
    assert_eq!(last(&f), GroupEdit::Fold(group(2), false));
    assert!(in_list(&h, CLIENTS[0]) && in_list(&h, OLD));
}

/// Ticked rows that nobody sees would go with a transfer of the others.
#[test]
fn folding_a_group_unticks_what_is_in_it() {
    let f = nested();
    let mut h = open(&f);
    click(&mut h, "Select");
    for name in [FIRST, OLD] {
        h.get_all_by_role_and_label(Role::CheckBox, name)
            .next()
            .unwrap()
            .click();
        h.run_ok();
    }
    let ticked = |h: &H| h.state().view.selection.as_ref().unwrap().ticked.len();
    assert_eq!(ticked(&h), 2);
    heading(&h, "Clients, 3 projects").click();
    h.run_ok();
    assert_eq!(ticked(&h), 1);
    let first = h.get_by_role_and_label(Role::CheckBox, FIRST);
    assert_eq!(first.accesskit_node().toggled(), Some(Toggled::True));
}

#[test]
fn a_project_moves_among_those_of_its_own_group_alone() {
    let f = nested();
    let all: Vec<_> = f.snapshot().projects.iter().map(|p| p.id).collect();
    let mut h = open(&f);
    let row = |h: &mut H, name: &str| {
        let mut rows = h.get_all_by_role_and_label(Role::Button, name);
        rows.find(|n| n.rect().right() < 260.).unwrap().focus();
        drop(rows);
        h.run_ok();
    };
    // The first of its group goes no further up, nor the last down.
    for (name, key) in [
        (CLIENTS[0], Key::ArrowUp),
        (CLIENTS[1], Key::ArrowDown),
        (TOOL, Key::ArrowUp),
        (SECOND, Key::ArrowDown),
    ] {
        row(&mut h, name);
        h.key_press_modifiers(Modifiers::ALT, key);
        h.run_ok();
        assert!(f.actions().is_empty(), "{name}: {:?}", f.actions());
    }
    // Dragged far over the rows of other groups, it lands at an end of its
    // own.
    let from = place(&h, CLIENTS[0]).center();
    let to = place(&h, TOOL).center() + vec2(0.0, 60.0);
    h.drag_at(from);
    h.run();
    h.hover_at(to);
    h.run();
    h.drop_at(to);
    h.run();
    assert!(place(&h, CLIENTS[1]).bottom() <= place(&h, CLIENTS[0]).top());
    assert!(place(&h, CLIENTS[0]).bottom() <= place(&h, "Old").top());
    let Some(Action::SetProjectOrder(order)) = f.actions().pop() else {
        panic!("{:?}", f.actions());
    };
    let shown = [all[0], all[1], all[3], all[2], all[4], all[5]];
    assert_eq!(order[..6], shown);
}

#[test]
fn a_project_goes_into_a_group_by_its_whole_name() {
    let f = nested();
    let first = f.snapshot().projects[0].id;
    let mut h = open(&f);
    let mut rows = h.get_all_by_role_and_label(Role::Button, FIRST);
    rows.find(|n| n.rect().right() < 260.)
        .unwrap()
        .click_secondary();
    drop(rows);
    h.run_ok();
    assert!(h.query_by_label("Move to Work").is_none(), "it is there");
    click(&mut h, "Move to Work > Clients > Old");
    assert_eq!(last(&f), GroupEdit::Move(vec![first], Some(group(3))));
}

#[test]
fn home_leads_to_the_groups_in_the_one_that_shows() {
    let f = nested();
    let mut h = open(&f);
    home(&mut h);
    let chosen = |h: &H, name: &str| {
        let node = h.get_by_label(name);
        node.accesskit_node().toggled() == Some(Toggled::True)
            || node.accesskit_node().is_selected() == Some(true)
    };
    assert!(chosen(&h, "Work (6)") && chosen(&h, "All of Work (6)"));
    click(&mut h, "Clients (3)");
    assert_eq!(last(&f), GroupEdit::Show(Some(group(2))));
    // Its own line says so, and there is one more for what is in it.
    assert!(chosen(&h, "Work (6)") && chosen(&h, "Clients (3)"));
    assert!(chosen(&h, "All of Clients (3)") && !chosen(&h, "All of Work (6)"));
    h.get_by_label("Clients, project group in Work");
    assert!(!in_list(&h, FIRST) && in_list(&h, CLIENTS[0]));
    click(&mut h, "Home (1)");
    assert!(in_list(&h, "recipes"));
    assert!(h.query_by_label_contains("All of").is_none());
}

/// One that has no room left goes on to the next line, whole. In what was
/// left of its own it would be a word or a sign wide.
#[test]
fn a_group_on_home_is_never_a_narrow_column() {
    // The smallest window with the text at 100, 125, 150 and 200 percent.
    for zoom in [1.0, 1.25, 1.5, 2.0] {
        let size = SMALLEST.map(|side| side / zoom);
        let mut h = build(nested(), Box::new(NoPicker), size, 1.0, false);
        home(&mut h);
        h.run_ok();
        let tall = |name: &str| h.get_by_label(name).rect().height();
        let one = tall("Main (0)");
        for name in ["Home (1)", "All of Work (6)", "Clients (3)", "Tools (1)"] {
            assert_eq!(tall(name), one, "{name} at {zoom}");
        }
    }
}

#[test]
fn a_new_group_goes_where_its_sheet_says_and_its_heading_shows() {
    let f = nested();
    let mut h = open(&f);
    click(&mut h, "Work, project group");
    click(&mut h, "New group…");
    h.get_by_label("Name of the group").type_text("tools");
    h.run_ok();
    click(&mut h, "Top level, what the new group is inside");
    click(&mut h, "Work");
    // One of that name is there.
    click(&mut h, "Create group");
    assert!(f.actions().is_empty(), "{:?}", f.actions());
    h.get_by_label("Name of the group").type_text(" to buy");
    h.run_ok();
    click(&mut h, "Create group");
    let Some(Action::GroupProjects(GroupEdit::Create { name, into, .. })) = f.actions().pop()
    else {
        panic!("{:?}", f.actions());
    };
    assert_eq!((name.as_str(), into), ("tools to buy", Some(group(1))));
    // The list goes on showing Work, which has it now.
    h.get_by_label("Work, project group");
    heading(&h, "tools to buy, 0 projects");
}

#[test]
fn the_sheet_of_all_groups_puts_one_into_another() {
    let f = nested();
    let mut h = open(&f);
    click(&mut h, "Work, project group");
    click(&mut h, "Manage groups…");
    h.get_by_label("4 projects are in the groups inside it.");
    // Among the ones in Work it is the last.
    let down = h.get_by_label("Move down Tools").accesskit_node();
    assert!(down.is_disabled());
    click(&mut h, "Move to… for Tools");
    assert!(
        h.query_by_label("Work > Tools").is_none(),
        "not into itself"
    );
    click(&mut h, "Work > Clients");
    assert_eq!(last(&f), GroupEdit::Put(group(4), Some(group(2))));
    save(&f, &mut h);
    h.get_by_role_and_label(Role::Button, "Clients (4)");
    click(&mut h, "Delete Clients");
    h.get_by_label_contains("What is in it moves to Work,");
    click(&mut h, "Delete group");
    save(&f, &mut h);
    let groups = f.snapshot().me.project_groups.clone();
    assert_eq!(groups.full_name(Some(group(4))), "Work > Tools");
    assert_eq!(groups.of(f.snapshot().projects[2].id), Some(group(1)));
}
