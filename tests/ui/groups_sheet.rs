//! The sheet of all project groups: moving projects, the order and the names
//! of the groups, and deleting one.

use super::project_groups::{FIRST, H, SECOND, archived, click, id, in_list, open, save};
use crate::ui_support::a11y::focused_name;
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;
use project_transfer::model::project_groups::GroupEdit;
use project_transfer::ui::Backend;

#[test]
fn a_group_is_deleted_without_showing_it() {
    let f = archived();
    let mut h = open(&f);
    click(&mut h, "Main, project group");
    click(&mut h, "Manage groups…");
    click(&mut h, "Delete Archive");
    h.get_by_label("Delete the group Archive?");
    click(&mut h, "Delete group");
    save(&f, &mut h);
    assert!(in_list(&h, FIRST) && in_list(&h, SECOND));
}

#[test]
fn the_sheet_moves_ticked_projects_and_orders_the_groups() {
    let f = archived();
    f.update(|s| {
        let edit = GroupEdit::Create {
            id: id(91),
            name: "Work".into(),
            into: None,
            projects: Vec::new(),
        };
        s.me.project_groups.apply(edit).unwrap();
    });
    let first = f.snapshot().projects[0].id;
    let mut h = open(&f);
    click(&mut h, "Main, project group");
    click(&mut h, "Manage groups…");
    // The group that shows is open, and its projects have boxes.
    h.get_by_role_and_label(Role::CheckBox, FIRST).click();
    h.run_ok();
    click(&mut h, "Move 1 project");
    click(&mut h, "Move to Work");
    let want = GroupEdit::Move(vec![first], Some(id(91)));
    assert_eq!(f.actions().last(), Some(&Action::GroupProjects(want)));
    save(&f, &mut h);
    click(&mut h, "Move up Work");
    let want = GroupEdit::Shift(id(91), true);
    assert_eq!(f.actions().last(), Some(&Action::GroupProjects(want)));
    // Renaming one comes back here.
    click(&mut h, "Rename Archive");
    click(&mut h, "Cancel");
    h.get_by_label("Project groups");
}

/// A group made from the sheet comes back to it as it was: Cancel keeps the
/// ticks, and the project list goes on showing the group it showed.
#[test]
fn a_group_made_in_the_sheet_leads_back_to_it() {
    let f = archived();
    let mut h = open(&f);
    click(&mut h, "Main, project group");
    click(&mut h, "Manage groups…");
    h.get_by_role_and_label(Role::CheckBox, FIRST).click();
    h.run_ok();
    click(&mut h, "Move 1 project");
    click(&mut h, "Move to new group…");
    click(&mut h, "Cancel");
    // Still ticked, so there is something to move.
    click(&mut h, "Move 1 project");
    click(&mut h, "Move to new group…");
    h.get_by_label("Name of the group").type_text("Work");
    h.run_ok();
    click(&mut h, "Create group");
    h.get_by_label("Rename Work");
    h.get_by_label("No projects in it.");
    save(&f, &mut h);
    // Home has one too, under the sheet.
    h.get_all_by_label("New group…").last().unwrap().click();
    h.run_ok();
    h.get_by_label("Name of the group").type_text("Later");
    h.run_ok();
    click(&mut h, "Create group");
    h.get_by_label("Rename Later");
    let shown = |a: &Action| matches!(a, Action::GroupProjects(GroupEdit::Show(_)));
    assert!(!f.actions().iter().any(shown));
    click(&mut h, "Done");
    h.get_by_label("Main, project group");
}

/// A control that goes off or away under the keyboard hands it to the title
/// of its group, and to Main's where the group is gone.
#[test]
fn the_keyboard_stays_with_its_group() {
    let f = archived();
    f.update(|s| {
        let edit = GroupEdit::Create {
            id: id(91),
            name: "Work".into(),
            into: None,
            projects: Vec::new(),
        };
        s.me.project_groups.apply(edit).unwrap();
    });
    let mut h = open(&f);
    let enter = |h: &mut H, name: &str| {
        h.get_all_by_label(name).last().unwrap().focus();
        h.run_ok();
        h.key_press(Key::Enter);
        h.run_ok();
        focused_name(h)
    };
    let tick = |h: &mut H| {
        h.get_by_role_and_label(Role::CheckBox, FIRST).focus();
        h.run_ok();
        h.key_press(Key::Space);
        h.run_ok();
    };
    enter(&mut h, "Main, project group");
    enter(&mut h, "Manage groups…");
    assert_eq!(enter(&mut h, "Move up Work"), "Work (0)");
    assert_eq!(enter(&mut h, "Move down Work"), "Work (0)");
    tick(&mut h);
    enter(&mut h, "Move 1 project");
    assert_eq!(enter(&mut h, "Move to Work"), "Main (0)");
    enter(&mut h, "Delete Work");
    assert_eq!(enter(&mut h, "Delete group"), "Main (1)");
    tick(&mut h);
    enter(&mut h, "Move 1 project");
    enter(&mut h, "Move to new group…");
    h.get_by_label("Name of the group").type_text("Later");
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
    assert_eq!(focused_name(&h), "Main (0)");
}

/// What is under the projects stays under the pointer as they are ticked.
#[test]
fn the_first_tick_moves_nothing() {
    let f = archived();
    let mut h = open(&f);
    click(&mut h, "Main, project group");
    click(&mut h, "Manage groups…");
    let before = h.get_by_label("Move ticked projects").rect();
    h.get_by_role_and_label(Role::CheckBox, FIRST).click();
    h.run_ok();
    let after = h.get_by_label("Move 1 project").rect();
    assert_eq!(before.left_top(), after.left_top());
}
