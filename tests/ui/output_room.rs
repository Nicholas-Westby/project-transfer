//! The room that the output of a run in the history gets in its sheet,
//! from the smallest text to the largest.

use super::chains::click;
use super::history_output::{going, opened, press, print, seeded};
use crate::ui_support::a11y::upright_bars;
use crate::ui_support::viewer::wheel;
use crate::ui_support::{FakeBackend, NoPicker, SIZE, SMALLEST, build};
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Outcome;

/// One bar moves it, in all the room that the rest of the sheet leaves.
#[test]
fn a_long_output_scrolls_in_one_place_with_the_buttons_in_sight() {
    for size in [SIZE, SMALLEST, [600., 400.], [450., 300.]] {
        let fake = FakeBackend::seeded();
        fake.update(|s| {
            // More runs than the history shows at once, too.
            for _ in 0..12 {
                let run = going(s);
                for n in 1..=300 {
                    print(s, run, &format!("line {n}"));
                }
                s.history.finish(run, Outcome::Exited(0));
            }
        });
        let mut h = build(fake, Box::new(NoPicker), size, 1.0, false);
        h.run_ok();
        h.get_by_label("History of Install git hooks")
            .click_accesskit();
        h.run_ok();
        press(&mut h, "Show output for run 12");
        let part = h.get_by_label_contains("Output of run 12");
        assert_eq!(part.accesskit_node().role(), Role::ScrollView);
        let part = part.rect();
        // It starts at its end, as the panel does.
        let last = h.get_by_label("line 300").rect();
        assert!(part.contains_rect(last), "{last:?} in {part:?}, {size:?}");
        let three = h.get_by_label("line 298").rect();
        assert!(part.contains_rect(three), "{three:?} in {part:?}, {size:?}");
        let mut bars = upright_bars(&h);
        // What is said over it has a bar of its own in a short window.
        bars.retain(|b| b.bottom() > part.top());
        assert_eq!(bars.len(), 1, "{bars:?} beside {part:?}, {size:?}");
        let window = h.ctx.content_rect();
        for button in ["Copy output", "Back to history"] {
            let button = h.get_by_label(button).rect();
            let shows = window.contains_rect(button) && button.top() > part.bottom();
            assert!(shows, "{button:?} under {part:?}, {size:?}");
        }
        if size == SIZE {
            assert!(part.height() > 0.55 * window.height(), "{part:?}");
        }
    }
}

/// At two and a half times the size, the smallest window has no room for
/// the output and what is over it. It got none at all.
#[test]
fn very_large_text_leaves_the_output_some_room() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let run = going(s);
        (1..=300).for_each(|n| print(s, run, &format!("line {n}")));
        s.history.finish(run, Outcome::Exited(0));
    });
    let mut h = build(fake, Box::new(NoPicker), [360., 240.], 1.0, false);
    h.run_ok();
    h.get_by_label("History of Install git hooks")
        .click_accesskit();
    h.run_ok();
    press(&mut h, "Show output for run 1");
    let part = h.get_by_label_contains("Output of run 1").rect();
    assert!(part.height() > 40.0, "{part:?}");
    // The sheet scrolls as well, and shows the rest of it.
    wheel(&mut h, part.center(), 0.0, -400.0);
    let part = h.get_by_label_contains("Output of run 1").rect();
    let last = h.get_by_label("line 300").rect();
    assert!(part.contains_rect(last), "{last:?} in {part:?}");
}

/// The window is drawn again while a text is on its way to its end, and
/// not once it is there: a pixel is more than three points at 30%.
#[test]
fn the_window_rests_at_every_text_size() {
    for percent in [30, 100, 250] {
        // Each number of lines ends at another part of a pixel.
        for lines in 300..312 {
            let fake = FakeBackend::seeded();
            fake.update(|s| {
                s.me.text_size = project_transfer::model::TextSize(percent);
                let run = going(s);
                (1..=lines).for_each(|n| print(s, run, &format!("line {n}")));
                s.history.finish(run, Outcome::Exited(0));
            });
            let mut h = build(fake, Box::new(NoPicker), SIZE, 1.0, false);
            click(&mut h, "History of Install git hooks");
            h.get_by_label_contains("Show output for run 1")
                .click_accesskit();
            let rests = h.run_ok().is_some();
            assert!(
                rests,
                "{lines} lines at {percent}% are drawn again for ever"
            );
        }
    }
}

/// A short one is all in sight, and no stop for the keyboard.
#[test]
fn a_short_output_takes_no_more_room_than_it_needs() {
    let (_, mut h) = seeded();
    press(&mut h, "Show output for run 1");
    assert!(h.query_by_label_contains("Output of run 1").is_none());
    assert!(upright_bars(&h).is_empty());
    let last = h.get_by_label("Error output: error: there is no v2.3.0");
    let under = h.get_by_label("Back to history").rect().top() - last.rect().bottom();
    assert!((0.0..60.).contains(&under), "{under}");
}

/// A line that fits in the main window's panel is one line here too.
#[test]
fn a_long_line_has_as_much_room_as_in_the_panel() {
    let line = "Compiling the garden planner ".repeat(4)[..90].to_string();
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let run = going(s);
        print(s, run, "Fetching hooks");
        print(s, run, &line);
    });
    let mut h = opened(&fake);
    press(&mut h, "Show output for run 1");
    let tall = |text: &str| h.get_by_label(text).rect().height();
    assert_eq!(tall(&line), tall("Fetching hooks"));
}
