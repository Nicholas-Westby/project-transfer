//! The viewer opens before its file is read, which can take a while from
//! another computer: what comes in must not take the keyboard away.

use crate::ui_support::SIZE;
use crate::ui_support::a11y::focused_name;
use crate::ui_support::viewer::{HERE, full, plain, reading, viewing};
use egui::Key;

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
    h.key_press(Key::Tab);
    h.run_ok();
    assert_eq!(focused_name(&h), "Close");
    file.here();
    h.run_ok();
    assert_eq!(focused_name(&h), "Close");
    file.both();
    h.run_ok();
    assert_eq!(focused_name(&h), "Close");
}
