//! Setting a Continuous push or pull: with which computer, and when it
//! stops by itself.

use super::chains::{click, enter};
use super::compact::H;
use crate::ui_support::a11y::{dialogs, name, nodes};
use crate::ui_support::continuous::{PUSH, push, seeded, theirs, turn_on};
use crate::ui_support::remote::{DESKTOP, LAPTOP, OPS};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::Key;
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, UiState};
use project_transfer::model::Direction;
use project_transfer::remote_commands::{Continuous, Stops, pull_files, push_files};
use std::sync::Arc;
use uuid::Uuid;

const GARDEN: Uuid = Uuid::from_u128(10);
const DESK: &str = "Desktop Swift Heron";
const FINCH: &str = "Laptop Quiet Finch";

fn add(fake: &Arc<FakeBackend>, kind: &str) -> H {
    let mut h = ui_harness(fake.clone());
    for name in ["Add command", "Built-in commands", kind] {
        click(&mut h, name);
    }
    h
}

fn plain(set: impl FnOnce(&mut UiState)) -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(set);
    fake
}

fn chosen(h: &H, role: Role, name: &str) -> bool {
    let n = h.get_by_role_and_label(role, name);
    let n = n.accesskit_node();
    n.toggled() == Some(Toggled::True) || n.data().is_selected() == Some(true)
}

fn ready(h: &H, button: &str) -> bool {
    let b = h.get_by_role_and_label(Role::Button, button);
    !b.accesskit_node().is_disabled()
}

fn says(h: &H, part: &str) -> bool {
    nodes(h).iter().any(|n| name(n).contains(part))
}

#[test]
fn adding_one_takes_the_computer_in_the_window_and_an_hour() {
    let fake = plain(|_| {});
    let mut h = add(&fake, "Continuous push");
    assert!(chosen(&h, Role::RadioButton, DESK));
    assert!(!chosen(&h, Role::RadioButton, FINCH));
    assert!(says(&h, "It never starts by itself."));
    assert!(says(&h, "stays as it is on both"));
    click(&mut h, "Add Continuous push");
    let set = Continuous {
        direction: Direction::Push,
        with: Some(DESKTOP),
        stops: Stops::IdleHour,
    };
    let none = String::new();
    assert_eq!(
        fake.actions(),
        [Action::ContinuousCommand(GARDEN, None, set, none)]
    );
    assert!(dialogs(&h).is_empty());
}

#[test]
fn another_computer_time_and_description_are_what_it_gets() {
    let fake = plain(|s| s.peers[1].peer.granted.may_pull_from_me = true);
    let mut h = add(&fake, "Continuous pull");
    click(&mut h, FINCH);
    assert!(!says(&h, "doesn't let this computer"));
    click(&mut h, "Only when I stop it");
    assert!(says(&h, "for as long as the app is open"));
    enter(&mut h, "Description (optional)", "Renders");
    click(&mut h, "Add Continuous pull");
    let set = Continuous {
        direction: Direction::Pull,
        with: Some(LAPTOP),
        stops: Stops::Never,
    };
    assert_eq!(
        fake.actions(),
        [Action::ContinuousCommand(
            GARDEN,
            None,
            set,
            "Renders".into()
        )]
    );
}

/// One for each computer and direction, so a second one starts with a
/// computer that has none.
#[test]
fn a_project_has_one_for_each_computer_and_direction() {
    let fake = seeded(|_| {});
    let mut h = add(&fake, "Continuous push");
    assert!(chosen(&h, Role::RadioButton, FINCH));
    assert!(ready(&h, "Add Continuous push"));
    click(&mut h, DESK);
    assert!(says(
        &h,
        "This project already has Continuous push to Desktop Swift Heron. Choose Edit on its row."
    ));
    assert!(!ready(&h, "Add Continuous push"));
    click(&mut h, "Continuous pull");
    assert!(chosen(&h, Role::RadioButton, DESK), "that way is free");
}

#[test]
fn what_the_other_computer_has_to_allow_is_said_before_it_is_run() {
    let closed = |s: &mut UiState| {
        s.peers[0].peer.granted = Default::default();
        s.remote_commands.clear();
    };
    let words = "Desktop Swift Heron doesn't let this computer push to it yet.";
    let h = add(&plain(closed), "Continuous push");
    assert!(says(&h, words));
    // It can be added all the same: the leave may come later.
    assert!(ready(&h, "Add Continuous push"));

    // A Push files that needs no approval is leave enough. One of another
    // project, one that asks each time and Pull files are not.
    let offering = |set: fn(&mut UiState)| plain(|s| (closed(s), set(s)).1);
    let h = add(
        &offering(|s| offer_push(s, false, false)),
        "Continuous push",
    );
    assert!(!says(&h, words));
    for set in [(|s| offer_push(s, true, false)) as fn(&mut UiState), |s| {
        offer_push(s, false, true)
    }] {
        let h = add(&offering(set), "Continuous push");
        assert!(says(&h, words));
    }
}

fn offer_push(s: &mut UiState, gated: bool, elsewhere: bool) {
    let mut theirs = s.projects[0].clone();
    let mut push = push_files(&[s.me.id], 5);
    push.remote.as_mut().unwrap().gated = gated;
    theirs.commands = vec![push, pull_files(&[s.me.id], 5)];
    if elsewhere {
        theirs.id = OPS;
    }
    let all = project_transfer::remote_commands::offered(&[theirs], s.me.id);
    s.remote_commands.insert(DESKTOP, all);
}

#[test]
fn edit_changes_one_and_says_when_that_stops_it() {
    let fake = seeded(|s| turn_on(s, push()));
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Edit Continuous push to Desktop Swift Heron");
    let stops = "It is on just now, and stops once you save this.";
    assert!(!says(&h, stops));
    click(&mut h, "4 hours");
    assert!(!says(&h, stops), "a new time takes effect as it goes on");
    click(&mut h, FINCH);
    assert!(says(&h, stops));
    click(&mut h, "Save command");
    let set = Continuous {
        direction: Direction::Push,
        with: Some(LAPTOP),
        stops: Stops::Idle(240),
    };
    assert_eq!(
        fake.actions(),
        [Action::ContinuousCommand(
            GARDEN,
            Some(PUSH),
            set,
            String::new()
        )]
    );
}

/// Saved without a change it sends nothing, and Escape closes it only
/// while there is nothing to lose.
#[test]
fn edit_without_a_change_changes_nothing() {
    let fake = seeded(|_| {});
    let mut h = ui_harness(fake.clone());
    let edit = "Edit Continuous push to Desktop Swift Heron";
    click(&mut h, edit);
    click(&mut h, "Save command");
    click(&mut h, edit);
    h.key_press(Key::Escape);
    h.run_ok();
    assert!(dialogs(&h).is_empty());
    click(&mut h, edit);
    click(&mut h, "15 minutes");
    h.key_press(Key::Escape);
    h.run_ok();
    assert_eq!(dialogs(&h).len(), 1);
    click(&mut h, "Cancel");
    assert!(dialogs(&h).is_empty());
    assert!(fake.actions().is_empty());
}

#[test]
fn delete_says_that_one_that_is_on_stops() {
    let fake = seeded(|s| turn_on(s, push()));
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Delete Continuous push to Desktop Swift Heron");
    assert!(says(&h, "It is on just now, and stops."));
    assert!(says(&h, "The files stay as they are on both computers."));
    click(&mut h, "Delete command");
    assert_eq!(fake.actions(), [Action::DeleteCommand(GARDEN, PUSH)]);
}

/// So does the sheet that deletes the project it is in, whoever started it.
#[test]
fn deleting_the_project_says_that_what_is_on_stops() {
    let fake = seeded(|s| turn_on(s, push()));
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Delete project");
    assert!(says(
        &h,
        "A continuous transfer of it is on just now, and stops."
    ));
    fake.update(|s| {
        let on = theirs(s, 0, Direction::Pull);
        turn_on(s, on);
    });
    h.run_ok();
    assert!(says(
        &h,
        "2 continuous transfers of it are on just now, and stop."
    ));
    fake.update(|s| s.continuous.clear());
    h.run_ok();
    assert!(!says(&h, "continuous transfer"));
}
