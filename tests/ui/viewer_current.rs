//! Which of the differences a person is at: it is counted beside the
//! buttons and has a line round it, so that going on shows something also
//! where the next one is in view already. The viewer opens at the first, so
//! "Next difference" goes to the second.

use crate::ui_support::SIZE;
use crate::ui_support::viewer::{HERE, THERE, pane, rect, viewing, wheel};
use egui::accesskit::Live;
use egui::{Color32, Rect, Shape, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::ui::App;

type H = Harness<'static, App>;

const NEXT: &str = "Next difference";
const PREVIOUS: &str = "Previous difference";

/// Two copies of `lines` lines, of which those `changed`, from 1, differ.
fn open(lines: usize, changed: &[usize]) -> H {
    let here: Vec<String> = (1..=lines).map(|n| format!("line {n}")).collect();
    let mut there = here.clone();
    for n in changed {
        there[n - 1] = format!("now {n}");
    }
    let mut h = viewing(SIZE, &here.join("\n"), &there.join("\n"));
    h.run_ok();
    h
}

fn press(h: &mut H, button: &str) {
    h.get_by_label(button).click();
    h.run_ok();
}

fn off(h: &H, button: &str) -> bool {
    h.get_by_label(button).accesskit_node().is_disabled()
}

/// What is round the lines of a difference in the copy called `name`, as
/// wide as that is: the preview's boxes behind it have outlines too.
fn frames(h: &H, name: &str) -> Vec<Rect> {
    let pane = pane(h, name).expand(0.5);
    let frames = h.output().shapes.iter().filter_map(|c| match &c.shape {
        Shape::Rect(r) if r.fill == Color32::TRANSPARENT && r.stroke.width > 0.0 => {
            Some(r.rect.intersect(c.clip_rect))
        }
        _ => None,
    });
    frames
        .filter(|r| r.width() > 100.0 && pane.contains_rect(*r))
        .collect()
}

/// Whether it says that line `n`, which differs, is the `at`th of `all`
/// differences: in words, and by the line round it in both copies.
#[track_caller]
fn is_at(h: &H, n: usize, (at, all): (usize, usize)) {
    let change = "“line” here, “now” on Desktop Swift Heron.";
    h.get_by_label(&format!("{at} of {all}. Line {n}: {change}"));
    for (name, word) in [(HERE, "line"), (THERE, "now")] {
        let line = rect(h, &format!("Line {n}, changed: {word} {n}"));
        let [frame] = frames(h, name)[..] else {
            panic!("{name}: {:?}", frames(h, name))
        };
        assert!(frame.contains(line.left_center()), "{frame:?} {line:?}");
        assert!((frame.height() - 18.0).abs() < 3.0, "{frame:?}");
        assert!((frame.width() - pane(h, name).width()).abs() < 3.0);
    }
}

#[test]
fn the_first_press_goes_to_the_second_difference() {
    let mut h = open(300, &[8, 11, 100]);
    is_at(&h, 8, (1, 3));
    assert!(off(&h, PREVIOUS));
    press(&mut h, NEXT);
    is_at(&h, 11, (2, 3));
    press(&mut h, NEXT);
    is_at(&h, 100, (3, 3));
    assert!(off(&h, NEXT) && !off(&h, PREVIOUS));
    press(&mut h, PREVIOUS);
    is_at(&h, 11, (2, 3));
    press(&mut h, PREVIOUS);
    is_at(&h, 8, (1, 3));
    assert!(off(&h, PREVIOUS));
}

/// Where nothing is left to scroll they are gone through all the same.
#[test]
fn differences_that_show_together_are_gone_through_one_by_one() {
    let mut h = open(300, &[10, 290, 294, 298]);
    for (at, n) in [(2, 290), (3, 294), (4, 298)] {
        assert!(!off(&h, NEXT), "{n}");
        press(&mut h, NEXT);
        is_at(&h, n, (at, 4));
    }
    assert!(off(&h, NEXT));
    press(&mut h, PREVIOUS);
    is_at(&h, 294, (3, 4));
    let mut h = open(10, &[3, 6]);
    is_at(&h, 3, (1, 2));
    press(&mut h, NEXT);
    is_at(&h, 6, (2, 2));
    assert!(off(&h, NEXT));
}

#[test]
fn scrolled_by_hand_the_count_is_of_what_shows() {
    let changed = [10, 150, 153, 290];
    let mut h = open(300, &changed);
    let over = rect(&h, HERE).center();
    wheel(&mut h, over, 0.0, -140.0 * 18.0);
    is_at(&h, 150, (2, 4));
    // The one gone to counts for as long as it shows.
    press(&mut h, NEXT);
    is_at(&h, 153, (3, 4));
    wheel(&mut h, over, 0.0, 5.0 * 18.0);
    is_at(&h, 153, (3, 4));
    // Between two, neither is where one is, and nothing moves.
    let place = |h: &H| [NEXT, PREVIOUS, HERE, THERE].map(|label| rect(h, label));
    let before = place(&h);
    let between = |h: &mut H| {
        wheel(h, over, 0.0, -10_000.0);
        wheel(h, over, 0.0, 70.0 * 18.0);
        assert!(h.query_by_label_contains(" of 4").is_none());
        assert_eq!(frames(h, HERE), []);
        for (now, before) in place(h).into_iter().zip(before) {
            // Lines are drawn on whole pixels, wherever they are scrolled to.
            let off = (now.min - before.min).abs().max_elem();
            assert!(off < 0.5, "{now:?} {before:?}");
        }
    };
    between(&mut h);
    press(&mut h, NEXT);
    is_at(&h, 290, (4, 4));
    between(&mut h);
    press(&mut h, PREVIOUS);
    is_at(&h, 153, (3, 4));
}

#[test]
fn a_press_on_the_strip_is_at_the_difference_it_goes_to() {
    let mut h = open(2_000, &[100, 700, 709, 1_900]);
    let strip = rect(&h, "Where the copies differ").shrink(2.0);
    let mark = strip.top() + 1_899.5 / 2_000.0 * strip.height();
    h.drag_at(pos2(strip.center().x, mark));
    h.run_ok();
    is_at(&h, 1_900, (4, 4));
    h.drop_at(pos2(strip.center().x, mark));
    h.run_ok();
    is_at(&h, 1_900, (4, 4));
    press(&mut h, PREVIOUS);
    is_at(&h, 709, (3, 4));
}

/// A screen reader says it as it changes, or a press would tell it nothing.
#[test]
fn the_count_is_said_when_it_changes_and_left_out_for_one_difference() {
    let h = open(300, &[8, 100]);
    let count = h.get_by_label("1 of 2. Line 8: “line” here, “now” on Desktop Swift Heron.");
    assert_eq!(count.accesskit_node().data().live(), Some(Live::Polite));
    let count = count.rect();
    assert!(count.left() >= rect(&h, NEXT).right(), "{count:?}");
    let h = open(300, &[150]);
    h.get_by_label("1 difference: line 150.");
    assert!(h.query_by_label_contains("1 of 1").is_none());
    assert!(off(&h, NEXT) && off(&h, PREVIOUS));
}
