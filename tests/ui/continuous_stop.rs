//! Stop is in sight and takes a click whatever a continuous push or pull is
//! at, in windows and with text of any size, wherever its user is.

use super::chains::click;
use super::compact::H;
use super::compact_reveal::click_at;
use super::continuous::{DOING, window};
use crate::ui_support::SMALLEST;
use crate::ui_support::a11y::{name, nodes};
use crate::ui_support::continuous::{PULL, PUSH, pull, push, theirs, turn_on};
use egui::{Rect, Vec2, vec2};
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Action, OnNow, Ongoing, UiState};
use project_transfer::model::{Direction, TextSize};

const STATES: [OnNow; 9] = [
    OnNow::Starting,
    OnNow::Waiting,
    OnNow::Moving {
        files: 3,
        percent: None,
    },
    OnNow::Moving {
        files: 12_000,
        percent: Some(61),
    },
    OnNow::Offline,
    OnNow::GivesWay,
    OnNow::Queues,
    OnNow::Away,
    OnNow::Trouble,
];

fn at(s: &mut UiState, now: OnNow) {
    s.continuous.clear();
    let stuck = u64::from(now == OnNow::Trouble);
    turn_on(
        s,
        Ongoing {
            now,
            stuck,
            ..push()
        },
    );
}

/// Where `name` is, which has to be in the window as a whole.
fn seen(h: &H, name: &str) -> Rect {
    let rect = h.get_by_label(name).rect();
    let window = h.ctx.content_rect();
    assert!(window.contains_rect(rect), "{name}: {rect} in {window}");
    rect
}

#[test]
fn the_bar_has_it_in_every_window() {
    let stop = format!("Stop: {DOING}");
    let (fake, mut h) = window(|s| at(s, OnNow::Starting));
    let sizes = [
        (100, SMALLEST.into()),
        (100, vec2(1500.0, 900.0)),
        // All of it twice as large leaves half as much room.
        (200, SMALLEST.into()),
        (100, Vec2::from(SMALLEST) / 2.0),
    ];
    for (percent, size) in sizes {
        fake.update(|s| s.me.text_size = TextSize(percent));
        h.set_size(size);
        for page in ["Home", "garden-planner"] {
            if page == "Home" {
                click(&mut h, page);
            } else {
                h.state_mut().view.selected = Some(super::continuous::GARDEN);
            }
            for now in STATES {
                fake.update(|s| at(s, now));
                h.run_ok();
                let before = fake.actions().len();
                let rect = seen(&h, &stop);
                click_at(&mut h, rect.center());
                let clicked = &fake.actions()[before..];
                let ends = [Action::StopCommand(PUSH)];
                assert_eq!(clicked, ends, "{now:?} on {page} at {percent} in {size}");
            }
        }
    }
}

/// So does the row, also while the folder is gone or the other computer is
/// off.
#[test]
fn the_row_has_it_in_every_state() {
    let stop = "Stop Continuous push to Desktop Swift Heron";
    let (fake, mut h) = window(|s| at(s, OnNow::Starting));
    for now in STATES {
        fake.update(|s| at(s, now));
        h.run_ok();
        h.get_by_label(stop).scroll_to_me();
        h.run_ok();
        let before = fake.actions().len();
        let rect = h.get_by_label(stop).rect();
        click_at(&mut h, rect.center());
        let clicked = &fake.actions()[before..];
        assert_eq!(clicked, [Action::StopCommand(PUSH)], "{now:?}");
    }
}

/// Where each Stop is, those of the bar first.
fn stops(h: &H) -> Vec<Rect> {
    let all = nodes(h).into_iter();
    all.filter(|n| name(n).starts_with("Stop: "))
        .map(|n| n.rect())
        .collect()
}

/// Has this many on, up to six.
fn several(s: &mut UiState, on: usize) {
    turn_on(s, push());
    turn_on(s, pull());
    for at in 0..2 {
        for direction in [Direction::Push, Direction::Pull] {
            let more = theirs(s, at, direction);
            turn_on(s, more);
        }
    }
    s.continuous.truncate(on);
}

/// The next one's Stop comes to stand where one just was, in a bar that
/// stays as tall and in the sheet of all of them.
#[test]
fn a_second_click_ends_no_other() {
    let bar = [2, 3, 4, 5, 6].map(|on| (on, false));
    for (on, sheet) in bar.into_iter().chain([(6, true)]) {
        let (fake, mut h) = window(|s| several(s, on));
        let mut first = 0;
        if sheet {
            first = stops(&h).len();
            click(&mut h, "Show all continuous transfers");
        }
        let at = stops(&h)[first].center();
        click_at(&mut h, at);
        fake.update(|s| _ = s.continuous.remove(0));
        h.step();
        h.step();
        click_at(&mut h, at);
        let what = format!("{on} on, in the sheet: {sheet}");
        assert_eq!(fake.actions(), [Action::StopCommand(PUSH)], "{what}");
        // Whoever goes for that one gets it.
        let next = stops(&h)[first].center();
        h.hover_at(next - vec2(0.0, 60.0));
        h.run_ok();
        click_at(&mut h, next);
        assert_eq!(fake.actions()[1..], [Action::StopCommand(PULL)], "{what}");
    }
}

/// The other computers go to sleep as the pointer is on one's Stop in the
/// sheet. What says so takes a line of each, and the others move.
#[test]
fn nor_does_a_click_as_the_lines_in_the_sheet_move() {
    let mut moved = 0;
    for n in 0..6 {
        let (fake, mut h) = window(|s| several(s, 6));
        h.set_size(vec2(1100.0, 1200.0));
        h.run_ok();
        let first = stops(&h).len();
        click(&mut h, "Show all continuous transfers");
        let at = stops(&h)[first + n].center();
        h.hover_at(at);
        h.run_ok();
        fake.update(|s| {
            for on in &mut s.continuous {
                on.now = OnNow::Offline;
            }
        });
        h.step();
        h.step();
        let now = stops(&h)[first..].to_vec();
        let other = now.iter().position(|r| r.contains(at));
        moved += usize::from(other.is_some_and(|other| other != n));
        click_at(&mut h, at);
        assert_eq!(fake.actions(), [], "on Stop {n}, now of {other:?}");
        // Whoever goes for one gets it.
        h.hover_at(now[n].center() - vec2(0.0, 60.0));
        h.run_ok();
        click_at(&mut h, now[n].center());
        assert_eq!(fake.actions().len(), 1);
    }
    assert!(moved > 0, "no Stop came to stand where another one was");
}
