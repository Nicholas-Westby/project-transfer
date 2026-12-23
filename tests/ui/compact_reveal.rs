//! A name chosen near the bottom of the window in the compact view: the
//! list moves until its row shows. The pointer stays where it is, so the
//! row's buttons come under it, and the second click of a double click
//! must not work one of them.

use super::chains::click;
use super::compact::{H, at, is_open};
use super::proposals_race::timed;
use super::run_times::next;
use super::sheet_stack::wheel;
use crate::ui_support::FakeBackend;
use crate::ui_support::a11y::{dialogs, focused_name};
use crate::ui_support::compact::{PULL, compact};
use crate::ui_support::remote::HOOKS;
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Action, CommandRun, OutputLine};
use std::sync::Arc;
use std::time::Duration;

const HOOKS_NAME: &str = "Install git hooks. Running…";

/// Names, with what is first and what is last in the row each opens.
const ROWS: [[&str; 3]; 5] = [
    [HOOKS_NAME, "Run Install git hooks", "Running…"],
    [
        "API token · Desktop Swift Heron",
        "Run API token",
        "Prints a token for the staging API.",
    ],
    [
        PULL,
        "Edit Pull files",
        "From this computer to Desktop Swift Heron, when that computer asks",
    ],
    [
        "Fetch dependencies",
        "Run Fetch dependencies",
        "Installs the packages the app needs.",
    ],
    ["Backup", "Run Backup", "Edit Backup"],
];

/// A window `size` points large, in which Install git hooks has printed
/// more than its row shows. Its frames are a twentieth of a second, to
/// tell a double click from a click a second later.
fn window(size: [f32; 2]) -> (Arc<FakeBackend>, H) {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        compact(s);
        let mut run = CommandRun::started(None);
        run.lines = (0..24)
            .map(|n| OutputLine::new(false, format!("line {n}")))
            .collect();
        s.command_runs.insert(HOOKS, run);
    });
    let mut h = timed(&fake);
    h.set_size(size.into());
    h.run_steps(6);
    (fake, h)
}

/// How far down the page shows: to the strip's edge, less the gap over it
/// and the margin of the page's card.
fn floor(h: &H) -> f32 {
    let strip = h.get_by_role_and_label(Role::Button, "Activity").rect();
    strip.top() - 8.0 - 36.0
}

/// Scrolls the page until the middle of the name `named` is at `y`.
fn put(h: &mut H, named: &str, y: f32) {
    let away = y - at(h, named).center().y;
    wheel(h, pos2(700.0, 120.0), away);
    h.run_steps(12);
    let off = at(h, named).center().y - y;
    assert!(off.abs() < 1.0, "{named} is {off} from {y}");
}

/// Presses and lets go of the pointer at `at`, without a move before it.
pub(super) fn click_at(h: &mut H, at: Pos2) {
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
}

/// Chooses the name `named` with the pointer.
fn choose(h: &mut H, named: &str) {
    let on = at(h, named).center();
    click_at(h, on);
}

#[test]
fn a_name_chosen_at_the_bottom_brings_its_row_into_view() {
    for [named, first, last] in ROWS {
        for keys in [false, true] {
            let (fake, mut h) = window([1100.0, 480.0]);
            let floor = floor(&h);
            put(&mut h, named, floor - 14.0);
            if keys {
                h.get_by_label(named).focus();
                h.run_steps(4);
                h.key_press(Key::Enter);
            } else {
                choose(&mut h, named);
            }
            h.run_steps(6);
            assert!(is_open(&h, named), "{named}, by keyboard: {keys}");
            let name = at(&h, named);
            assert!(name.top() > 50.0, "{named} at {name:?}");
            for part in [first, last] {
                let r = at(&h, part);
                assert!(
                    r.top() >= name.bottom() && r.bottom() <= floor,
                    "{part} at {r:?}, under {name:?} and above {floor}"
                );
            }
            if keys {
                assert_eq!(focused_name(&h), named);
            }
            assert!(fake.actions().is_empty());
        }
    }
}

/// With no room for all of it, what was chosen stays in sight.
#[test]
fn a_row_taller_than_the_window_starts_under_its_name() {
    let (_, mut h) = window([1100.0, 270.0]);
    let floor = floor(&h);
    put(&mut h, HOOKS_NAME, floor - 14.0);
    choose(&mut h, HOOKS_NAME);
    h.run_steps(6);
    assert!(at(&h, "Running…").bottom() > floor, "it fits after all");
    let (name, run) = (at(&h, HOOKS_NAME), at(&h, "Run Install git hooks"));
    assert!(name.top() > 50.0 && run.bottom() < floor, "{name:?}");
}

/// The sheet of a computer's commands scrolls by itself.
#[test]
fn a_name_in_a_computers_list_brings_its_row_into_view_too() {
    let (_, mut h) = window([900.0, 700.0]);
    click(&mut h, "2 remote commands");
    h.set_size(vec2(900.0, 330.0));
    h.run_steps(6);
    let floor = h.get_by_label("Close").rect().top();
    let named = "Tail logs in ops";
    h.get_by_label(named).focus();
    h.run_steps(4);
    h.key_press(Key::Enter);
    h.run_steps(6);
    let (name, run) = (at(&h, named), at(&h, "Run Tail logs in ops"));
    assert!(
        run.top() >= name.bottom() && run.bottom() <= floor,
        "{run:?} under {name:?} and above {floor}"
    );
}

/// Opens `named` where its row takes the page along, and says where each
/// of `buttons` is then: always there, however far down the name was.
fn places(h: &mut H, named: &str, buttons: &[&str]) -> Vec<Pos2> {
    let y = floor(h) - 14.0;
    put(h, named, y);
    choose(h, named);
    h.run_steps(30);
    let found = buttons.iter().map(|b| at(h, b).center()).collect();
    click(h, named);
    assert!(!is_open(h, named));
    found
}

/// Chooses `named` with the pointer where `button` is once the row shows.
fn choose_under(h: &mut H, named: &str, button: &str, place: Pos2) {
    put(h, named, place.y);
    click_at(h, place);
    h.step();
    let now = at(h, button);
    assert!(now.contains(place), "{button} at {now:?}, not at {place:?}");
}

#[test]
fn a_second_click_works_no_button_that_came_under_the_pointer() {
    let hooks = [
        "Run Install git hooks",
        "Stop Install git hooks",
        "Edit Install git hooks",
        "Delete Install git hooks",
        "Copy output of Install git hooks",
    ];
    let deps = [
        "Run Fetch dependencies",
        "Edit Fetch dependencies",
        "Delete Fetch dependencies",
    ];
    for (named, buttons) in [(HOOKS_NAME, &hooks[..]), ("Fetch dependencies", &deps[..])] {
        let (fake, mut h) = window([1100.0, 480.0]);
        let places = places(&mut h, named, buttons);
        for (button, place) in buttons.iter().zip(places) {
            choose_under(&mut h, named, button, place);
            click_at(&mut h, place);
            h.run_steps(2);
            assert!(fake.actions().is_empty(), "{button}: {:?}", fake.actions());
            assert!(dialogs(&h).is_empty(), "{button} opened a sheet");
            assert!(is_open(&h, named), "{button}");
            click(&mut h, named);
        }
    }
}

/// Only for as long as a second click may be the end of a double click.
#[test]
fn the_buttons_work_a_second_later_and_at_once_where_the_pointer_goes_to_one() {
    let (named, stop) = (HOOKS_NAME, "Stop Install git hooks");
    let (fake, mut h) = window([1100.0, 480.0]);
    let place = places(&mut h, named, &[stop])[0];
    choose_under(&mut h, named, stop, place);
    h.run_ok();
    // Drawn again once that second is over, or the next click would still
    // land on nothing, however late it comes.
    let wait = next(&mut h);
    assert!(wait <= Duration::from_secs(1), "{wait:?}");
    h.run_steps(20);
    click_at(&mut h, place);
    h.run_steps(2);
    assert_eq!(fake.actions(), [Action::StopCommand(HOOKS)]);
    click(&mut h, named);
    choose_under(&mut h, named, stop, place);
    let edit = at(&h, "Edit Install git hooks").center();
    h.hover_at(edit);
    h.step();
    click_at(&mut h, edit);
    h.run_steps(4);
    h.get_by_label("Edit command");
}
