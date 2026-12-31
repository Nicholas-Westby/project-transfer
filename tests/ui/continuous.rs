//! Continuous push and pull, in the window: a command's row turns one on
//! and off, and a bar says that it is on wherever its user is.

use super::chains::click;
use super::compact::H;
use super::compact_reveal::click_at;
use crate::ui_support::a11y::{dialogs, name, nodes};
use crate::ui_support::continuous::{PULL, PUSH, pull, push, seeded, turn_on};
use crate::ui_support::remote::DESKTOP;
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui::{Rect, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, CommandRun, HowOn, OnNow, Ongoing, RunStatus, UiState};
use std::sync::Arc;
use uuid::Uuid;

const ROW: &str = "Continuous push to Desktop Swift Heron";
pub(super) const DOING: &str = "Pushing garden-planner to Desktop Swift Heron as it changes";
pub(super) const GARDEN: Uuid = Uuid::from_u128(10);

pub(super) fn window(set: impl FnOnce(&mut UiState)) -> (Arc<FakeBackend>, H) {
    let fake = seeded(set);
    let h = ui_harness(fake.clone());
    (fake, h)
}

fn enabled(h: &H, button: &str) -> bool {
    let b = h.get_by_role_and_label(Role::Button, button);
    !b.accesskit_node().is_disabled()
}

/// All that the window says in words.
pub(super) fn says(h: &H, part: &str) -> bool {
    nodes(h).iter().any(|n| name(n).contains(part))
}

pub(super) fn turned_off(s: &mut UiState) {
    s.continuous.clear();
    s.command_runs.remove(&PUSH);
}

/// Each control under the bar, or beside it, and where it is.
fn page(h: &H) -> Vec<(String, Rect)> {
    let all = nodes(h).into_iter();
    all.filter(|n| n.accesskit_node().role() == Role::Button)
        .map(|n| (name(&n), n.rect()))
        .collect()
}

#[test]
fn run_turns_one_on_and_stop_ends_it() {
    let (fake, mut h) = window(|_| {});
    assert!(says(
        &h,
        "From this computer to Desktop Swift Heron, as files change here. Stops after 1 hour \
         without a change."
    ));
    assert!(h.query_by_label(&format!("Stop {ROW}")).is_none());
    click(&mut h, &format!("Run {ROW}"));
    assert_eq!(fake.actions(), [Action::RunContinuous(GARDEN, PUSH)]);
    fake.update(|s| turn_on(s, push()));
    h.run_ok();
    assert!(!enabled(&h, &format!("Run {ROW}")));
    assert!(says(&h, "On · 2 pushes"));
    assert!(says(&h, "14:03:31  Pushed plan.md."), "its output is open");
    click(&mut h, &format!("Stop {ROW}"));
    assert_eq!(fake.actions()[1..], [Action::StopCommand(PUSH)]);
}

#[test]
fn one_without_a_computer_says_so_and_cannot_run() {
    let (_, h) = window(|s| s.peers.retain(|p| p.peer.id != DESKTOP));
    assert!(says(&h, "No computer is chosen for it. Choose Edit"));
    assert!(!enabled(&h, "Run Continuous push"));
    assert!(enabled(&h, "Run Continuous pull from Laptop Quiet Finch"));
}

/// Why it ended is for its row, and no sheet opens for it.
#[test]
fn one_that_ended_by_itself_says_so_in_its_row() {
    let (_, h) = window(|s| {
        let mut run = CommandRun::started(None);
        run.status = RunStatus::Exited(None);
        run.state = Some(HowOn {
            words: "Stopped 15:20 · nothing changed for 1 hour".into(),
            look: false,
        });
        s.command_runs.insert(PUSH, run);
    });
    assert!(says(&h, "Stopped 15:20 · nothing changed for 1 hour"));
    assert!(enabled(&h, &format!("Run {ROW}")));
    assert!(dialogs(&h).is_empty());
    assert!(!says(&h, "as it changes"));
}

#[test]
fn the_list_and_home_say_it_at_the_project() {
    let (_, mut h) = window(|s| {
        let on = Ongoing { left: 1, ..push() };
        turn_on(s, on);
    });
    let said = "Pushing to Desktop Swift Heron as it changes: 1 file changed on Desktop Swift \
                Heron, left alone.";
    let row = nodes(&h).iter().map(name).find(|n| n.contains(said));
    assert!(row.is_some_and(|n| n.starts_with("garden-planner")));
    click(&mut h, "Home");
    let card = nodes(&h).iter().map(name).find(|n| {
        n.starts_with("garden-planner.") && n.contains("Pushing to Desktop Swift Heron as it")
    });
    let card = card.expect("garden-planner on Home");
    assert!(card.contains("1 file changed on Desktop Swift Heron, left alone"));
}

/// Whatever one says, nothing under the bar moves for it, in a window of
/// any width.
#[test]
fn the_page_stays_where_it_is_while_one_is_on() {
    let states: [fn(&mut Ongoing); 8] = [
        |on| on.now = OnNow::Starting,
        |on| {
            on.now = OnNow::Moving {
                files: 12_000,
                percent: Some(61),
            }
        },
        |on| on.now = OnNow::Queues,
        |on| on.now = OnNow::Offline,
        |on| on.now = OnNow::Away,
        |on| on.now = OnNow::GivesWay,
        |on| (on.left, on.stuck) = (200, 30),
        |on| (on.files, on.passes) = (9_999, 9_999),
    ];
    let (fake, mut h) = window(|s| turn_on(s, push()));
    for width in (450..1500).step_by(90) {
        h.set_size(vec2(width as f32, 700.0));
        fake.update(|s| {
            s.continuous[0] = Ongoing {
                project: GARDEN,
                ..push()
            }
        });
        h.run_ok();
        let was = page(&h);
        for (i, state) in states.iter().enumerate() {
            fake.update(|s| {
                let mut on = Ongoing {
                    project: GARDEN,
                    ..push()
                };
                state(&mut on);
                s.continuous[0] = on;
            });
            h.run_ok();
            let is = page(&h);
            assert_eq!(was.len(), is.len());
            for ((n, a), (_, b)) in was.iter().zip(&is) {
                assert!((a.min - b.min).length() < 0.6, "{width}, {i}: {n} {a} {b}");
            }
        }
    }
}

/// The bar comes as Run is clicked and moves the page under the pointer:
/// the second click of a double click lands on nothing.
#[test]
fn a_second_click_on_run_does_nothing_more() {
    let (fake, mut h) = window(|_| {});
    let run = format!("Run {ROW}");
    h.get_by_label(&run).scroll_to_me();
    h.run_ok();
    let button = h.get_by_label(&run).rect().shrink(2.0);
    let mut moved = 0.0;
    for at in [button.center_top(), button.center(), button.center_bottom()] {
        fake.update(turned_off);
        // The bar moves the page as it goes, too.
        h.run_steps(8);
        let was = h.get_by_label("Edit Fetch dependencies").rect().top();
        let before = fake.actions().len();
        h.hover_at(at);
        h.step();
        click_at(&mut h, at);
        assert_eq!(fake.actions().len(), before + 1);
        fake.update(|s| turn_on(s, push()));
        h.step();
        moved = h.get_by_label("Edit Fetch dependencies").rect().top() - was;
        click_at(&mut h, at);
        h.step();
        assert_eq!(fake.actions().len(), before + 1, "{:?}", fake.actions());
        assert!(dialogs(&h).is_empty());
        h.run_steps(8);
    }
    assert!(moved > 30.0, "nothing came under the pointer: {moved}");
}

/// With the first line gone, the next one's Stop is under the pointer.
#[test]
fn a_second_click_on_stop_leaves_the_next_one_on() {
    let (fake, mut h) = window(|s| {
        turn_on(s, push());
        turn_on(s, pull());
    });
    let first = h.get_by_label(&format!("Stop: {DOING}")).rect().center();
    let second = "Stop: Pulling garden-planner from Laptop Quiet Finch as it changes";
    h.hover_at(first);
    h.step();
    click_at(&mut h, first);
    assert_eq!(fake.actions(), [Action::StopCommand(PUSH)]);
    fake.update(|s| _ = s.continuous.remove(0));
    h.step();
    assert!(h.get_by_label(second).rect().contains(first));
    click_at(&mut h, first);
    h.step();
    assert_eq!(fake.actions().len(), 1, "{:?}", fake.actions());
    // Later it is meant for that one.
    h.run_steps(8);
    click_at(&mut h, first);
    assert_eq!(fake.actions()[1..], [Action::StopCommand(PULL)]);
}
