//! The keyboard keeps its control (`keeps_keyboard`) on Home, in the sheet
//! of all project groups, in the inbox and on the cards of changed files,
//! while groups, projects, messages and files come and go around it. Where
//! the control itself goes with what it did, something near it has the
//! keyboard then.

use super::chains::click;
use super::compact::H;
use super::keeps_keyboard::{Happens, LEAVES, MESSAGE, PAIRS, PROJECT, RUNS, on, sweep, there};
use crate::ui_support::a11y::focused_name;
use crate::ui_support::shots::home::{listed, waiting};
use crate::ui_support::{FakeBackend, sample_preview, ui_harness};
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{TransferState, UiState};
use project_transfer::model::project_groups::{ARCHIVE, GroupEdit};
use project_transfer::transfer::changed::Edit;
use project_transfer::transfer::listed::Listed;
use project_transfer::ui::Backend;
use std::sync::Arc;
use uuid::Uuid;

const GROUP: Happens = ("a group comes, before the others", |s, on| {
    let id = Uuid::from_u128(95);
    let groups = &mut s.me.project_groups;
    if groups.get(id).is_some() {
        groups.apply(GroupEdit::Delete(id)).unwrap();
    }
    if on {
        let name = "Studio".to_string();
        let projects = Vec::new();
        let edits = [
            GroupEdit::Create {
                id,
                name,
                into: None,
                projects,
            },
            GroupEdit::Shift(id, true),
        ];
        for edit in edits {
            groups.apply(edit).unwrap();
        }
    }
});
const MOVES: Happens = ("a project moves to another group", |s, on| {
    let last = s.projects.last().unwrap().id;
    let to = on.then_some(Uuid::from_u128(90));
    let edit = GroupEdit::Move(vec![last], to);
    s.me.project_groups.apply(edit).unwrap();
});
/// All of them: a message's button is named by its place among them.
const MESSAGES: Happens = ("the messages come", |s, on| {
    s.notifications = Default::default();
    if on {
        MESSAGE.1(s, true);
    }
});
const NOTE: Happens = ("another note arrives", |s, on| {
    let id = Uuid::from_u128(96);
    let notes = Arc::make_mut(&mut s.scratchpad);
    notes.retain(|e| e.id != id);
    if on {
        let mut first = notes[0].clone();
        (first.id, first.now.note.name) = (id, "Tap plan".into());
        notes.insert(0, first);
    }
});
const PUSHED: Happens = ("another push arrives", |s, on| {
    let id = Uuid::from_u128(97);
    s.arrivals.retain(|a| a.id != id);
    if on {
        let mut first = s.arrivals[0].clone();
        (first.id, first.project_name) = (id, "allotment".into());
        s.arrivals.insert(0, first);
    }
});
/// The project with changed files is the first of the seed's.
const FILE: Happens = ("a check finds one more file", |s, on| {
    let checked = s.changes.checked.values_mut();
    let c = checked.max_by_key(|c| c.list.here.len()).unwrap();
    let list = Arc::make_mut(&mut c.list);
    let rel = "a-new-file.md";
    list.here.retain(|l| l.rel != rel);
    if on {
        let first = Listed {
            folder: list.folders[0].0,
            rel: rel.into(),
            edit: Edit::Added,
        };
        list.here.insert(0, first);
    }
});

fn grouped(s: &mut UiState) {
    let edit = GroupEdit::Create {
        id: Uuid::from_u128(90),
        name: ARCHIVE.into(),
        into: None,
        projects: Vec::new(),
    };
    s.me.project_groups.apply(edit).unwrap();
}

#[test]
fn on_home() {
    let events = [GROUP, MOVES, MESSAGE, LEAVES, PAIRS, PROJECT];
    sweep(&events, grouped, |h| click(h, "Home"), 12);
}

#[test]
fn in_the_sheet_of_all_groups() {
    let open = |h: &mut H| {
        click(h, "Home");
        click(h, "Manage groups…");
    };
    sweep(&[GROUP, MOVES, PROJECT], grouped, open, 5);
}

/// The list on the left has each project's name too.
#[test]
fn on_the_ticks_of_a_group_and_under_them() {
    let f = FakeBackend::seeded();
    f.update(grouped);
    let mut h = ui_harness(f.clone());
    click(&mut h, "Home");
    click(&mut h, "Manage groups…");
    let last = f.snapshot().projects.last().unwrap().name.clone();
    h.get_by_role_and_label(Role::CheckBox, &last).focus();
    h.run_ok();
    for on in [true, false] {
        assert_eq!(after(&f, &mut h, |s| PROJECT.1(s, on)), last);
    }
    enter(&mut h, "Tick all");
    assert_eq!(focused_name(&h), "Clear ticks");
    h.key_press(Key::Enter);
    h.run_ok();
    assert_eq!(focused_name(&h), "Tick all");
}

#[test]
fn in_the_inbox() {
    let set = |s: &mut UiState| *s = waiting().snapshot();
    let open = |h: &mut H| {
        h.get_by_label_contains("Inbox. ").click();
        h.run_ok();
    };
    sweep(&[MESSAGES, NOTE, PUSHED, LEAVES], set, open, 6);
}

#[test]
fn on_the_cards_of_changed_files() {
    let set = |s: &mut UiState| *s = listed(0).snapshot();
    let events = [FILE, MESSAGE, LEAVES, PAIRS, PROJECT, RUNS];
    sweep(&events, set, |_| (), 25);
}

/// Enter on the control named `of`.
fn enter(h: &mut H, of: &str) {
    on(h, of);
    h.key_press(Key::Enter);
    h.run_ok();
}

/// Has `f` show `change`, and says what has the keyboard then.
fn after(f: &FakeBackend, h: &mut H, change: impl FnOnce(&mut UiState)) -> String {
    f.update(change);
    h.run_ok();
    focused_name(h)
}

fn files(s: &mut UiState, change: impl FnOnce(&mut Vec<Listed>)) {
    let checked = s.changes.checked.values_mut();
    let c = checked.max_by_key(|c| c.list.here.len()).unwrap();
    change(&mut Arc::make_mut(&mut c.list).here);
}

/// Pressed twice, it starts one push: it is off while the files go, and
/// what has the keyboard after it only opens more.
#[test]
fn a_push_leaves_the_keyboard_on_its_card_or_right_under() {
    let f = listed(0);
    let mut h = ui_harness(f.clone());
    let push = "Push 2 changes, delete 1 file on Desktop Swift Heron";
    enter(&mut h, push);
    assert_eq!(focused_name(&h), push);
    assert!(!there(&h, push), "it is on");
    h.key_press(Key::Enter);
    h.run_ok();
    assert_eq!(f.actions().len(), 1);
    let now = after(&f, &mut h, |s| files(s, |l| l.clear()));
    assert_eq!(now, "More ways to transfer");
}

/// Several sheets come between the button and what it did.
#[test]
fn the_keyboard_comes_back_from_the_sheets_to_a_card_that_went() {
    let f = listed(0);
    let mut h = ui_harness(f.clone());
    enter(&mut h, "Replace the copy on this computer… Cargo.toml");
    after(&f, &mut h, |s| s.transfer = TransferState::Preparing);
    after(&f, &mut h, |s| {
        s.transfer = TransferState::Ready(sample_preview(s));
    });
    assert!(there(&h, "Cancel"), "no preview");
    let now = after(&f, &mut h, |s| {
        s.transfer = TransferState::Idle;
        let checked = s.changes.checked.values_mut();
        let c = checked.max_by_key(|c| c.list.both.len()).unwrap();
        Arc::make_mut(&mut c.list).both.clear();
    });
    assert_eq!(now, "More ways to transfer");
}

#[test]
fn lines_that_a_button_brought_get_the_keyboard() {
    let f = listed(45);
    let mut h = ui_harness(f.clone());
    enter(&mut h, "Show all 48");
    assert_eq!(focused_name(&h), "data/samples/sample-005.csv, new");
    h.key_press(Key::Space);
    h.run_ok();
    let now = after(&f, &mut h, |s| files(s, |l| l.truncate(2)));
    assert_eq!(now, "data/samples/sample-005.csv, new");
    enter(&mut h, "Show the new list");
    assert_eq!(focused_name(&h), "src/beds/layout.rs, changed");
}

#[test]
fn check_now_has_the_keyboard_again_after_the_check() {
    let ways = [
        ("Home", None),
        ("Home", Some("New group…")),
        ("garden-planner, rename project", None),
    ];
    for (place, meanwhile) in ways {
        let f = waiting();
        let mut h = ui_harness(f.clone());
        // A project's page shows from the start.
        if place == "Home" {
            click(&mut h, place);
        }
        assert!(there(&h, place));
        on(&mut h, "Check now");
        let first = f.snapshot().projects[0].id;
        after(&f, &mut h, |s| s.changes.checking = Some(first));
        assert!(!there(&h, "Check now"));
        if let Some(of) = meanwhile {
            on(&mut h, of);
        }
        let now = after(&f, &mut h, |s| s.changes.checking = None);
        assert_eq!(now, meanwhile.unwrap_or("Check now"));
    }
}

#[test]
fn what_is_dismissed_hands_the_keyboard_on() {
    let f = waiting();
    f.update(|s| {
        PUSHED.1(s, true);
        MESSAGE.1(s, true);
        MESSAGE.1(s, true);
    });
    let mut h = ui_harness(f.clone());
    h.get_by_label_contains("Inbox. ").click();
    h.run_ok();
    let last = f.snapshot().arrivals[1].project_name.clone();
    enter(&mut h, "Dismiss push to allotment");
    let now = after(&f, &mut h, |s| PUSHED.1(s, false));
    assert_eq!(now, format!("Dismiss push to {last}"));
    h.key_press(Key::Enter);
    h.run_ok();
    let now = after(&f, &mut h, |s| s.arrivals.clear());
    assert_eq!(now, "Inbox");
    enter(&mut h, "Dismiss all");
    let now = after(&f, &mut h, |s| s.notifications = Default::default());
    assert_eq!(now, "Inbox");
}

/// A row of Home goes with it, so the project's own row has the keyboard.
#[test]
fn a_project_opened_from_home_has_the_keyboard_in_the_list() {
    let f = waiting();
    let mut h = ui_harness(f.clone());
    click(&mut h, "Home");
    let name = format!("{}. ", f.snapshot().projects[0].name);
    let row = h.get_all_by_label_contains(&name).last().unwrap();
    row.focus();
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
    h.get_by_label("Delete project");
    assert!(focused_name(&h).starts_with(&name), "{}", focused_name(&h));
}

/// The button to choose some is gone once the empty group has one.
#[test]
fn the_first_project_of_a_group_gets_the_keyboard() {
    let f = waiting();
    let archive = Uuid::from_u128(90);
    f.update(|s| {
        grouped(s);
        let show = GroupEdit::Show(Some(archive));
        s.me.project_groups.apply(show).unwrap();
    });
    let mut h = ui_harness(f.clone());
    click(&mut h, "Home");
    on(&mut h, "Choose projects to move…");
    let now = after(&f, &mut h, |s| MOVES.1(s, true));
    let name = f.snapshot().projects.last().unwrap().name.clone();
    assert!(now.starts_with(&name), "{now}");
}
