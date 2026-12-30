//! Enter in a search field goes on to the first result, and presses
//! nothing there: also when it is held down or pressed twice.

use super::chains::{click, enter};
use super::compact::{H, is_open};
use super::proposals_race::timed;
use crate::ui_support::FakeBackend;
use crate::ui_support::a11y::{dialogs, focused_name};
use crate::ui_support::compact::{compact, every_kind};
use crate::ui_support::recovery;
use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::UiState;
use std::sync::Arc;

const SEARCH: &str = "Search commands";
const DEPS: &str = "Fetch dependencies";

/// Frames of a twentieth of a second, to tell two quick presses from two.
fn window(set: impl FnOnce(&mut UiState)) -> (Arc<FakeBackend>, H) {
    let fake = FakeBackend::seeded();
    fake.update(set);
    let mut h = timed(&fake);
    h.run_steps(6);
    (fake, h)
}

fn press(h: &mut H, key: Key) {
    h.key_press(key);
    h.run_steps(2);
}

/// Enter going down, once more for as long as it is held, or up.
fn enter_key(h: &mut H, pressed: bool) {
    h.event(Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    h.step();
}

#[test]
fn enter_leads_from_the_search_to_the_first_command_found() {
    for (view, first) in [
        (compact as fn(&mut UiState), DEPS),
        (every_kind, "Run Fetch dependencies"),
    ] {
        let (fake, mut h) = window(view);
        enter(&mut h, SEARCH, "fetch");
        press(&mut h, Key::Enter);
        assert_eq!(focused_name(&h), first);
        // On from there, not from the top of the window again: to what is
        // next in the row, or past the list where its one name is all.
        press(&mut h, Key::Tab);
        let next = focused_name(&h);
        assert!(next.ends_with(DEPS) || next == "Tour · Folders", "{next}");
        assert!(fake.actions().is_empty() && dialogs(&h).is_empty());
        h.get_by_label("Showing 1 of 6 commands");
    }
}

/// A heading or a Run button that is off takes no keyboard.
#[test]
fn it_goes_to_the_first_control_that_can_be_used() {
    let (_, mut h) = window(every_kind);
    enter(&mut h, SEARCH, "hooks");
    let run = h.get_by_label("Run Install git hooks");
    assert!(run.accesskit_node().is_disabled(), "it runs");
    press(&mut h, Key::Enter);
    assert_eq!(focused_name(&h), "Running… Output of Install git hooks");
}

#[test]
fn enter_in_the_list_of_a_computers_commands_does_the_same() {
    for (view, first) in [
        (compact as fn(&mut UiState), "Tail logs in ops"),
        (every_kind, "Run Tail logs in ops"),
    ] {
        let (fake, mut h) = window(view);
        click(&mut h, "2 remote commands");
        enter(&mut h, "Search remote commands", "ops");
        press(&mut h, Key::Enter);
        assert_eq!(focused_name(&h), first);
        assert!(fake.actions().is_empty());
    }
}

#[test]
fn with_nothing_found_the_keyboard_stays_in_the_search() {
    let (_, mut h) = window(compact);
    enter(&mut h, SEARCH, "unmatched");
    press(&mut h, Key::Enter);
    assert_eq!(focused_name(&h), SEARCH);
    // And goes on typing there.
    h.get_by_label(SEARCH).type_text("x");
    h.run_ok();
    let typed = h.get_by_label(SEARCH).accesskit_node().value();
    assert_eq!(typed.as_deref(), Some("unmatchedx"));
}

/// Run has the keyboard once Enter led to it.
#[test]
fn enter_held_down_or_pressed_twice_runs_nothing() {
    let (fake, mut h) = window(every_kind);
    enter(&mut h, SEARCH, "fetch");
    // As a system sends it for a key that is held.
    for _ in 0..30 {
        enter_key(&mut h, true);
    }
    enter_key(&mut h, false);
    h.run_steps(2);
    assert_eq!(focused_name(&h), "Run Fetch dependencies");
    // The second press of two quick ones.
    enter_key(&mut h, true);
    enter_key(&mut h, false);
    h.run_steps(2);
    assert!(fake.actions().is_empty() && dialogs(&h).is_empty());
    assert_eq!(focused_name(&h), "Run Fetch dependencies");
    // One that comes later is meant: this command asks before it runs.
    h.run_steps(12);
    press(&mut h, Key::Enter);
    assert_eq!(dialogs(&h).len(), 1);
}

/// Opening a name does no harm, so nothing holds it up.
#[test]
fn in_the_compact_view_a_second_enter_opens_the_name_at_once() {
    let (fake, mut h) = window(compact);
    enter(&mut h, SEARCH, "fetch");
    for pressed in [true, false, true, false] {
        enter_key(&mut h, pressed);
    }
    h.run_steps(2);
    assert!(is_open(&h, DEPS));
    assert!(fake.actions().is_empty());
}

/// The files that can be got back, and the text of Help.
#[test]
fn the_other_searches_lead_to_what_they_found_too() {
    let fake = recovery::seeded();
    let mut h = timed(&fake);
    h.run_steps(6);
    for b in ["Settings", "Advanced", "Recovery history…"] {
        click(&mut h, b);
    }
    enter(&mut h, "Search recovery history", "Calendar");
    press(&mut h, Key::Enter);
    let first = focused_name(&h);
    assert!(
        first.starts_with("Restore src/Calendar.cs from"),
        "{first:?}"
    );
    let (_, mut h) = window(|_| ());
    click(&mut h, "Help");
    enter(&mut h, "Search help", "command");
    press(&mut h, Key::Enter);
    assert_eq!(focused_name(&h), "Help text");
    enter(&mut h, "Search help", "xyzzy");
    press(&mut h, Key::Enter);
    assert_eq!(focused_name(&h), "Search help");
}
