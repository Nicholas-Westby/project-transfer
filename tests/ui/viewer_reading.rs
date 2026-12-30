//! The viewer opens before its file is read, which can take a while from
//! another computer: what comes in must not take the keyboard away.

use crate::ui_support::SIZE;
use crate::ui_support::a11y::focused_name;
use crate::ui_support::pictures::plans;
use crate::ui_support::viewer::{HERE, full, plain, reading, reading_of, viewing};
use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::Queryable;

const BOX: &str = "Include this file in the push";

/// Where it is once the copies are there doesn't depend on how long they
/// took, and it is on something all along.
#[test]
fn the_keyboard_starts_at_the_same_place_however_long_a_read_takes() {
    for ((here, there), first) in [
        (plain(10, 0), BOX),
        (plain(300, 0), HERE),
        (full(300, 0), "Next difference"),
        (("Seeds\0".into(), "Twine\0".into()), BOX),
    ] {
        let mut at_once = viewing(SIZE, &here, &there);
        at_once.run_ok();
        assert_eq!(focused_name(&at_once), first);
        for steps in [1, 2, 5] {
            let (file, mut h) = reading(SIZE, &here, &there);
            file.opens();
            h.run_steps(steps);
            if steps > 2 {
                assert_eq!(focused_name(&h), BOX, "while it is read");
            }
            file.here();
            h.run_steps(steps);
            file.both();
            h.run_ok();
            assert_eq!(focused_name(&h), first, "{steps} frames each");
        }
    }
}

#[test]
fn a_keyboard_that_was_moved_while_the_file_is_read_stays_there() {
    let (here, there) = full(300, 0);
    let (file, mut h) = reading(SIZE, &here, &there);
    file.opens();
    h.run_ok();
    for on in ["Wrap lines", "Close"] {
        h.key_press(Key::Tab);
        h.run_ok();
        assert_eq!(focused_name(&h), on);
    }
    file.here();
    h.run_ok();
    assert_eq!(focused_name(&h), "Close");
    file.both();
    h.run_ok();
    assert_eq!(focused_name(&h), "Close");
}

/// Whoever unticks the file while the other copy is still read looks at its
/// box, and the next key is meant for that too.
#[test]
fn a_keyboard_that_pressed_something_while_a_copy_is_read_stays_there() {
    let (here, there) = full(300, 0);
    let texts = || reading(SIZE, &here, &there);
    let pictures = || reading_of(SIZE, "docs/plan.png", plans());
    for (copies, first) in [
        (&texts as &dyn Fn() -> _, "Next difference"),
        (&pictures, "Side by side"),
    ] {
        for key in [Key::Space, Key::Enter] {
            for presses in [false, true] {
                let (file, mut h) = copies();
                file.opens();
                h.run_ok();
                file.here();
                h.run_ok();
                assert_eq!(focused_name(&h), BOX);
                if presses {
                    h.key_press(key);
                    h.run_ok();
                    assert_eq!(file.asked().len(), 1, "{key:?} pressed nothing");
                }
                file.both();
                h.run_ok();
                let now = if presses { BOX } else { first };
                assert_eq!(focused_name(&h), now, "{key:?}");
            }
        }
    }
}

/// Held a moment too long on the file's line, Enter comes again and again
/// while the viewer has the keyboard, on the box that unticks the file.
#[test]
fn enter_held_as_the_viewer_opens_presses_nothing_in_it() {
    let (here, there) = full(300, 0);
    let (file, mut h) = reading(SIZE, &here, &there);
    let mut key = |pressed, repeat| {
        h.input_mut().events.push(Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed,
            repeat,
            modifiers: Modifiers::NONE,
        });
        h.step();
        h.step();
    };
    file.opens();
    key(true, false);
    for step in 0..6 {
        if step == 3 {
            file.both();
        }
        key(true, true);
    }
    key(false, false);
    assert_eq!(file.asked(), []);
    h.run_ok();
    assert_eq!(focused_name(&h), "Next difference");
    h.get_by_label("Line 6, changed: line 6 ");
}
