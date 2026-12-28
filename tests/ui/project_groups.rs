//! The groups of the project list, such as an archive: swapping between
//! them, moving projects, and the menu of a project's row, which also shows
//! its folders in the file manager.

use crate::ui_support::a11y::focused_name;
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::model::Os;
use project_transfer::model::project_groups::{ARCHIVE, GroupEdit};
use project_transfer::ui::{App, Backend};
use std::sync::Arc;
use uuid::Uuid;

type H = Harness<'static, App>;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

const FIRST: &str = "garden-planner";
const SECOND: &str = "tide-tables";

fn open(f: &Arc<FakeBackend>) -> H {
    ui_harness(f.clone())
}

fn click(h: &mut H, label: &str) {
    h.get_by_label(label).click();
    h.run_ok();
}

fn in_list(h: &H, name: &str) -> bool {
    let mut rows = h.query_all_by_role_and_label(Role::Button, name);
    rows.any(|n| n.rect().right() < 260.)
}

fn row<'a>(h: &'a H, name: &'a str) -> egui_kittest::Node<'a> {
    let mut rows = h.get_all_by_role_and_label(Role::Button, name);
    rows.find(|n| n.rect().right() < 260.).expect("its row")
}

fn row_menu(h: &mut H, name: &str) {
    row(h, name).click_secondary();
    h.run_ok();
}

/// Has the settings take what the window asked of them, as the core does.
fn save(f: &FakeBackend, h: &mut H) {
    for a in f.actions() {
        if let Action::GroupProjects(edit) = a {
            f.update(|s| drop(s.me.project_groups.apply(edit)));
        }
    }
    h.run_ok();
}

/// The seed with its second project in a group called Archive.
fn archived() -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(|s| {
        let edit = GroupEdit::Create {
            id: id(90),
            name: ARCHIVE.into(),
            projects: vec![s.projects[1].id],
        };
        s.me.project_groups.apply(edit).unwrap();
    });
    f
}

fn reveal(folder: &str) -> String {
    match Os::current() {
        Os::MacOs => format!("Reveal {folder} in Finder"),
        Os::Windows => format!("Reveal {folder} in File Explorer"),
        Os::Linux => format!("Open {folder} in file manager"),
    }
}

#[test]
fn the_menu_of_a_row_shows_each_of_its_folders() {
    let f = FakeBackend::seeded();
    let p = f.snapshot().projects[0].clone();
    let mut h = open(&f);
    row_menu(&mut h, FIRST);
    for folder in &p.folders {
        let words = reveal(&folder.name);
        let item = h.get_by_label(&words);
        let off = item.accesskit_node().is_disabled();
        assert_eq!(off, folder.local_path.is_none(), "{}", folder.name);
    }
    click(&mut h, &reveal(&p.folders[1].name));
    assert_eq!(f.actions(), [Action::RevealFolder(p.id, p.folders[1].id)]);
}

#[test]
fn the_menu_opens_from_the_keyboard_and_gives_it_back() {
    let f = FakeBackend::seeded();
    let mut h = open(&f);
    row(&h, FIRST).focus();
    h.run_ok();
    h.key_press_modifiers(Modifiers::SHIFT, Key::F10);
    h.run_ok();
    let first = f.snapshot().projects[0].folders[0].name.clone();
    assert_eq!(focused_name(&h), reveal(&first));
    h.key_press(Key::Escape);
    h.run_ok();
    assert!(focused_name(&h).starts_with(FIRST), "{}", focused_name(&h));
}

#[test]
fn archiving_a_project_takes_it_out_of_the_list_until_it_is_moved_back() {
    let f = FakeBackend::seeded();
    let second = f.snapshot().projects[1].id;
    let mut h = open(&f);
    row_menu(&mut h, SECOND);
    click(&mut h, "Move to Archive");
    assert!(!in_list(&h, SECOND) && in_list(&h, FIRST));
    save(&f, &mut h);
    assert!(!in_list(&h, SECOND), "also once it is saved");

    click(&mut h, "Main, project group");
    click(&mut h, "Archive (1)");
    save(&f, &mut h);
    assert!(in_list(&h, SECOND) && !in_list(&h, FIRST));
    h.get_by_label("Archive, project group");
    row_menu(&mut h, SECOND);
    click(&mut h, "Move to Main");
    let last = f.actions().last().cloned();
    let want = GroupEdit::Move(vec![second], None);
    assert_eq!(last, Some(Action::GroupProjects(want)));
    assert!(!in_list(&h, SECOND));
}

#[test]
fn a_new_group_takes_a_name_and_shows() {
    let f = FakeBackend::seeded();
    let mut h = open(&f);
    click(&mut h, "Projects");
    click(&mut h, "New group…");
    h.get_by_label("Name of the group").type_text("Garden");
    h.run_ok();
    click(&mut h, "Create group");
    h.get_by_label("Garden, project group");
    assert!(!in_list(&h, FIRST));
    // What is in it was never there to transfer, and Main is a click away.
    click(&mut h, "Garden, project group");
    click(&mut h, "Main (2)");
    assert!(in_list(&h, FIRST));
}

#[test]
fn a_name_in_use_is_refused_in_the_sheet() {
    let f = archived();
    let mut h = open(&f);
    click(&mut h, "Main, project group");
    click(&mut h, "New group…");
    h.get_by_label("Name of the group").type_text("archive");
    h.run_ok();
    click(&mut h, "Create group");
    assert!(f.actions().is_empty(), "{:?}", f.actions());
    h.get_by_label("Create group");
}

#[test]
fn deleting_a_group_asks_first_and_deletes_no_project() {
    let f = archived();
    let mut h = open(&f);
    click(&mut h, "Main, project group");
    click(&mut h, "Archive (1)");
    save(&f, &mut h);
    click(&mut h, "Archive, project group");
    assert!(
        h.query_by_label("Delete group Main…").is_none(),
        "Main always stays"
    );
    click(&mut h, "Delete group Archive…");
    click(&mut h, "Delete group");
    assert_eq!(
        f.actions().last(),
        Some(&Action::GroupProjects(GroupEdit::Delete(id(90))))
    );
    save(&f, &mut h);
    assert!(in_list(&h, FIRST) && in_list(&h, SECOND));
}

#[test]
fn ticked_projects_move_together_from_the_panel_and_from_a_row() {
    for from_row in [false, true] {
        let f = FakeBackend::seeded();
        let s = f.snapshot();
        let mut h = open(&f);
        click(&mut h, "Select");
        for name in [FIRST, SECOND] {
            click(&mut h, name);
        }
        match from_row {
            true => {
                let mut all = h.get_all_by_label(FIRST);
                let tick = all.find(|n| n.rect().right() < 260.).unwrap();
                tick.click_secondary();
                drop(all);
                h.run_ok();
                h.get_by_label("2 ticked projects");
            }
            false => click(&mut h, "Move to group"),
        }
        click(&mut h, "Move to Archive");
        let actions = f.actions();
        let Some(Action::GroupProjects(GroupEdit::Create { projects, .. })) = actions.last() else {
            panic!("{actions:?}")
        };
        assert_eq!(*projects, [s.projects[0].id, s.projects[1].id]);
    }
}

#[test]
fn the_keyboard_stays_in_the_panel_once_the_projects_moved() {
    let f = FakeBackend::seeded();
    f.update(|s| {
        let edit = GroupEdit::Create {
            id: id(90),
            name: ARCHIVE.into(),
            projects: Vec::new(),
        };
        s.me.project_groups.apply(edit).unwrap();
    });
    let mut h = open(&f);
    click(&mut h, "Main, project group");
    click(&mut h, "Move several projects…");
    click(&mut h, FIRST);
    h.get_by_label("Move to group").focus();
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
    h.get_by_label("Move to Archive").focus();
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
    save(&f, &mut h);
    assert!(h.query_by_label("Move to group").is_none());
    assert_eq!(focused_name(&h), "Select all");
}

#[test]
fn a_group_is_deleted_without_showing_it() {
    let f = archived();
    let mut h = open(&f);
    click(&mut h, "Main, project group");
    assert!(h.query_by_label("Delete group Main…").is_none());
    click(&mut h, "Delete group Archive…");
    h.get_by_label("Delete the group Archive?");
    click(&mut h, "Delete group");
    save(&f, &mut h);
    assert!(in_list(&h, FIRST) && in_list(&h, SECOND));
}

#[test]
fn the_title_starts_moving_several_projects_out_of_a_group() {
    let f = archived();
    let both: Vec<_> = f.snapshot().projects.iter().map(|p| p.id).collect();
    f.update(|s| {
        let groups = &mut s.me.project_groups;
        let edits = [
            GroupEdit::Move(both.clone(), Some(id(90))),
            GroupEdit::Show(Some(id(90))),
        ];
        for edit in edits {
            groups.apply(edit).unwrap();
        }
    });
    let mut h = open(&f);
    click(&mut h, "Archive, project group");
    click(&mut h, "Move several projects…");
    for name in [FIRST, SECOND] {
        click(&mut h, name);
    }
    click(&mut h, "Move to group");
    click(&mut h, "Move to Main");
    let want = GroupEdit::Move(both, None);
    assert_eq!(f.actions().last(), Some(&Action::GroupProjects(want)));
}
