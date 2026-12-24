//! A proposal of several items when not all of it goes through: one that
//! comes back with a problem opens with its reason and the keyboard, one
//! that can't be accepted says so while it is folded, and deciding goes on
//! from there. What each item shows is in proposals.rs.

use super::proposals::{settle, with};
use super::proposals_race::timed;
use crate::ui_support::a11y::focused_name;
use crate::ui_support::proposals::{self, DEPLOY};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::proposals::State;
use project_transfer::ui::App;

type H = Harness<'static, App>;

const TAKEN: &str = "garden-planner has a command with that name now. Reject this.";

/// The heading of the item with the number `at`, whatever its state.
pub(super) fn heading(h: &H, at: usize) -> String {
    let starts = format!("{at}. ");
    h.get_all_by_role(Role::Button)
        .filter_map(|n| n.accesskit_node().label())
        .find(|name| name.starts_with(&starts))
        .unwrap()
}

fn toggle(h: &mut H, at: usize) {
    let name = heading(h, at);
    h.get_by_label(&name).click_accesskit();
    settle(h);
}

fn open(h: &H, at: usize) -> bool {
    let name = heading(h, at);
    let node = h.get_by_label(&name);
    node.accesskit_node().data().is_expanded().unwrap()
}

pub(super) fn off(h: &H, name: &str) -> bool {
    h.get_by_label(name).accesskit_node().is_disabled()
}

fn press(h: &mut H, name: &str) {
    h.get_by_label(name).focus();
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
}

/// The core took in a decision: `accepted` are saved, and the item at
/// `failed` came back.
fn taken_in(fake: &FakeBackend, accepted: &[usize], failed: usize) {
    fake.update(|s| {
        let command = s.projects[0].commands[0].id;
        let items = &mut s.proposals[0].items;
        for at in accepted {
            items[*at].state = State::Accepted { command };
        }
        items[failed].problem = Some(TAKEN.into());
    });
}

/// Its reason shows nowhere but in the item, which was folded.
#[test]
fn what_accept_all_could_not_save_opens_with_its_reason() {
    let fake = with(proposals::with_groups);
    let mut h = ui_harness(fake.clone());
    settle(&mut h);
    toggle(&mut h, 2);
    press(&mut h, "Accept all");
    assert_eq!(fake.actions().len(), 1);
    taken_in(&fake, &[1], 0);
    settle(&mut h);
    let name = "1. New command: Package in garden-planner, Needs attention";
    assert_eq!(heading(&h, 1), name);
    assert!(open(&h, 1), "folded, so nothing says why");
    h.get_by_label(TAKEN);
    assert_eq!(focused_name(&h), name);
    h.get_by_label("You accepted 1 item. 1 item could not be accepted and still waits.");
    assert!(!off(&h, "Reject"));
}

/// Opening it changes nothing about it, so the sheet doesn't ask for that.
#[test]
fn an_item_that_cannot_be_accepted_says_so_while_it_is_folded() {
    let fake = with(proposals::ten);
    let mut h = ui_harness(fake.clone());
    settle(&mut h);
    fake.update(|s| s.projects[0].commands.retain(|c| c.id != DEPLOY));
    for at in [2, 4, 5, 6, 7, 8, 9, 10] {
        toggle(&mut h, at);
    }
    assert_eq!(
        heading(&h, 9),
        "9. Change to a command that is gone in garden-planner, Needs attention"
    );
    h.get_by_label(
        "Item 9 can't be accepted as it is. Open it to see why, or decide each item on its own.",
    );
    assert!(off(&h, "Accept all"));
    toggle(&mut h, 9);
    h.get_by_label("The command it changes is gone from this computer. Reject it.");
    h.get_by_label("Item 9 can't be accepted as it is. Decide each item on its own.");
    press(
        &mut h,
        "Reject the change to a command that is gone in garden-planner",
    );
    fake.update(|s| s.proposals[0].items[8].state = State::Rejected);
    settle(&mut h);
    assert!(!off(&h, "Accept all"), "the rest was read");
}

/// Each was open for its second, which is all that Accept all asks.
#[test]
fn accept_all_goes_with_every_item_folded_a_second_after_the_last_one() {
    let fake = with(proposals::with_groups);
    let mut h = timed(&fake);
    h.run_steps(25);
    let second = heading(&h, 2);
    h.get_by_label(&second).click_accesskit();
    h.run_steps(25);
    assert!(!off(&h, "Accept all"));
    let second = heading(&h, 2);
    h.get_by_label(&second).click_accesskit();
    h.run_steps(3);
    assert!(!open(&h, 1) && !open(&h, 2));
    assert!(off(&h, "Accept all"), "it moved just now");
    h.run_steps(25);
    assert!(!off(&h, "Accept all"));
    h.get_by_label("Accept all").click_accesskit();
    h.run_steps(2);
    assert_eq!(fake.actions().len(), 1, "{:?}", fake.actions());
}

/// The same words for one item and for several. Then why it still waits,
/// in a line that stays, so that the button doesn't move as it turns on.
#[test]
fn the_line_over_accept_all_says_what_it_waits_for() {
    let mut h = timed(&with(proposals::ten));
    h.run_steps(3);
    h.get_by_label("Review items 2, 4, 5, 6, 7, 8, 9 and 10 before accepting all.");
    let mut h = timed(&with(proposals::with_groups));
    h.run_steps(25);
    h.get_by_label("Review item 2 before accepting all.");
    let second = heading(&h, 2);
    h.get_by_label(&second).click_accesskit();
    h.run_steps(4);
    let waits = "Accept all turns on once item 2 has shown for a second.";
    h.get_by_label(waits);
    assert!(off(&h, "Accept all"));
    let at = h.get_by_label("Accept all").rect();
    h.run_steps(25);
    assert!(h.query_by_label(waits).is_none());
    h.get_by_label("You have reviewed every item that waits.");
    assert!(!off(&h, "Accept all"));
    assert_eq!(h.get_by_label("Accept all").rect(), at);
}

/// One button at the end decides the last one, so it has to show.
#[test]
fn the_last_item_waiting_says_to_open_it_first() {
    let fake = with(|s| {
        proposals::with_groups(s);
        s.proposals[0].items[0].state = State::Rejected;
    });
    let mut h = ui_harness(fake);
    settle(&mut h);
    assert!(!off(&h, "Reject"));
    toggle(&mut h, 2);
    h.get_by_label("Open item 2 to decide it.");
    for name in ["Reject", "Accept"] {
        let button = h.get_by_label(name).accesskit_node();
        assert!(button.is_disabled(), "{name}");
        assert_eq!(
            button.description().as_deref(),
            Some("Open item 2 to decide it."),
            "{name}"
        );
    }
}

/// The reason comes to show above the buttons, which stay where the
/// keyboard is.
#[test]
fn an_item_that_comes_back_leaves_the_keyboard_on_its_accept() {
    let fake = with(proposals::with_groups);
    let mut h = ui_harness(fake.clone());
    settle(&mut h);
    press(&mut h, "Accept Package in garden-planner");
    taken_in(&fake, &[], 0);
    h.run_ok();
    h.get_by_label(TAKEN);
    assert_eq!(focused_name(&h), "Accept Package in garden-planner");
}

/// The problem it had says nothing of the decision after it.
#[test]
fn rejecting_an_item_that_came_back_goes_on_to_the_next() {
    let fake = with(proposals::ten);
    let mut h = ui_harness(fake.clone());
    settle(&mut h);
    press(&mut h, "Accept Lint in garden-planner");
    taken_in(&fake, &[], 0);
    settle(&mut h);
    press(&mut h, "Reject Lint in garden-planner");
    fake.update(|s| {
        s.proposals[0].items[0].state = State::Rejected;
        s.proposals[0].items[0].problem = None;
    });
    h.run_ok();
    assert_eq!(
        focused_name(&h),
        "2. New command: Run tests in garden-planner, Reviewing"
    );
    h.get_by_label("You rejected Lint in garden-planner. 8 items still wait.");
}

/// A line that says so comes to show above what is being typed in.
#[test]
fn the_reply_keeps_the_keyboard_when_another_proposal_comes() {
    let fake = with(proposals::new_one);
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Reply to Desktop Swift Heron").focus();
    h.run_ok();
    fake.update(proposals::another);
    h.run_ok();
    h.get_by_label("Another proposal waits after this one.");
    assert_eq!(focused_name(&h), "Reply to Desktop Swift Heron");
}
