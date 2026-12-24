//! Where two copies differ shows along the whole file: a strip beside the
//! bar that scrolls them has a mark for each difference and a frame round
//! the part in view, and a press or a drag on it goes there. The view opens
//! at the first difference.

use crate::ui_support::a11y::{name, nodes, upright_bars};
use crate::ui_support::viewer::{HERE, THERE, rect, viewing, wheel};
use crate::ui_support::{SIZE, SMALLEST};
use egui::accesskit::Action;
use egui::{Pos2, Rect, Shape, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::ui::App;

type H = Harness<'static, App>;

const STRIP: &str = "Where the copies differ";

/// Two copies of `lines` lines, of which those `changed`, from 1, differ.
fn copies(lines: usize, changed: &[usize]) -> (String, String) {
    let here: Vec<String> = (1..=lines).map(|n| format!("line {n}")).collect();
    let mut there = here.clone();
    for n in changed {
        there[n - 1] = format!("line {n} otherwise");
    }
    (here.join("\n"), there.join("\n"))
}

fn open(lines: usize, changed: &[usize]) -> H {
    let (here, there) = copies(lines, changed);
    let mut h = viewing(SIZE, &here, &there);
    h.run_ok();
    h
}

/// Whether line `n`, which differs, is all in view in both copies.
fn differs_in_view(h: &H, n: usize) -> bool {
    let words = ["", " otherwise"].map(|more| format!("Line {n}, changed: line {n}{more}"));
    [HERE, THERE].iter().zip(words).all(|(pane, line)| {
        let line = h.query_by_label(&line);
        line.is_some_and(|l| rect(h, pane).expand(0.5).contains_rect(l.rect()))
    })
}

/// The first line that shows whole.
fn first_line(h: &H) -> usize {
    let top = rect(h, HERE).top() - 0.5;
    let number = |label: String| -> Option<usize> {
        let digits = label.strip_prefix("Line ")?;
        let end = digits.find(|c: char| !c.is_ascii_digit())?;
        digits[..end].parse().ok()
    };
    let lines = nodes(h).into_iter().filter_map(|n| {
        let line = number(name(&n))?;
        (n.rect().top() >= top).then_some(line)
    });
    lines.min().expect("a line")
}

/// What is drawn on the strip: its marks, from the top, and the frame.
fn drawn(h: &H) -> (Vec<Rect>, Rect) {
    let strip = rect(h, STRIP);
    let (mut marks, mut frames) = (Vec::new(), Vec::new());
    for c in &h.output().shapes {
        if let Shape::Rect(r) = &c.shape
            && strip.expand(0.5).contains_rect(r.rect)
        {
            if r.fill == egui::Color32::TRANSPARENT {
                frames.push(r.rect);
            } else if r.rect.height() < strip.height() {
                marks.push(r.rect);
            }
        }
    }
    // Two lines, one inside the other.
    let frame = frames.into_iter().reduce(Rect::union);
    (marks, frame.expect("a frame"))
}

/// The place on the strip that stands for line `n` of `lines`.
fn at(h: &H, n: usize, lines: usize) -> Pos2 {
    // The frame's lines have the strip's edge to themselves.
    let strip = rect(h, STRIP).shrink(2.0);
    let down = (n as f32 - 0.5) / lines as f32;
    pos2(strip.center().x, strip.top() + down * strip.height())
}

#[test]
fn a_strip_beside_the_bar_marks_every_difference() {
    let h = open(2_000, &[100, 700, 1_900]);
    let (strip, pane) = (rect(&h, STRIP), rect(&h, HERE));
    let bars = upright_bars(&h);
    assert_eq!(bars.len(), 1, "it is no second bar: {bars:?}");
    assert!(strip.left() >= bars[0].right(), "{strip:?} {bars:?}");
    assert!((strip.top() - pane.top()).abs() < 1.0 && (strip.bottom() - pane.bottom()).abs() < 1.0);
    let marks = drawn(&h).0;
    assert_eq!(marks.len(), 3, "{marks:?}");
    for (mark, n) in marks.iter().zip([100, 700, 1_900]) {
        let line = at(&h, n, 2_000);
        assert!(mark.expand(1.0).contains(line), "{n}: {mark:?} {line:?}");
        assert!(
            mark.height() >= 4.0 && mark.width() >= 14.0,
            "{n}: {mark:?}"
        );
    }
}

/// On a screen with one pixel to a point, a gap less than a pixel would be
/// a shade.
#[test]
fn many_differences_show_apart_from_each_other() {
    let every: Vec<usize> = (8..1_420).step_by(14).collect();
    let marks = drawn(&open(1_500, &every)).0;
    assert_eq!(marks.len(), 101);
    for pair in marks.windows(2) {
        let gap = pair[1].top() - pair[0].bottom();
        assert!(gap >= 1.0 && pair[0].height() >= 1.0, "{pair:?}");
        assert_eq!(pair[0].bottom().fract(), 0.0, "{pair:?}");
        assert_eq!(pair[1].top().fract(), 0.0, "{pair:?}");
    }
}

/// The frame's two lines cover no mark, however little shows of the file.
#[test]
fn a_difference_in_view_shows_whole_inside_the_frame() {
    for lines in [100, 2_000, 30_000] {
        for n in [1, lines / 3, lines * 3 / 4, lines] {
            let (marks, frame) = drawn(&open(lines, &[n]));
            let inside = frame.shrink(2.0).expand(0.1);
            assert!(
                inside.contains_rect(marks[0]),
                "{n} of {lines}: {marks:?} {frame:?}"
            );
        }
    }
    // Beside one longer than what shows, its sides still do.
    let long: Vec<usize> = (200..800).collect();
    let (marks, frame) = drawn(&open(2_000, &long));
    let (mark, inside) = (marks[0], frame.shrink(1.9));
    assert!(mark.height() > frame.height());
    assert!(inside.left() <= mark.left() && mark.right() <= inside.right());
}

#[test]
fn a_press_on_the_mark_of_one_line_in_a_huge_file_shows_that_line() {
    let mut h = open(30_000, &[5, 12_345, 29_990]);
    for n in [12_345, 29_990, 5] {
        assert!(!differs_in_view(&h, n), "{n}");
        // Anywhere on its mark, a few points of which are hundreds of lines.
        let marks = drawn(&h).0;
        let here = at(&h, n, 30_000);
        // Its ends are on whole pixels.
        let mark = marks.iter().find(|m| m.expand(1.0).contains(here));
        let pos = mark.expect("its mark").center_bottom() - egui::vec2(0.0, 0.5);
        h.drag_at(pos);
        h.run_ok();
        assert!(differs_in_view(&h, n), "{n} as the button goes down");
        h.drop_at(pos);
        h.run_ok();
        assert!(differs_in_view(&h, n), "{n} once it is up");
    }
}

/// Pressed and let go within one frame, as a tap on a slow screen is.
#[test]
fn a_quick_click_goes_there_too() {
    let mut h = open(30_000, &[5, 12_345]);
    let pos = at(&h, 12_345, 30_000);
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let events = [egui::Event::PointerMoved(pos), button(true), button(false)];
    h.input_mut().events.extend(events);
    h.run_ok();
    assert!(differs_in_view(&h, 12_345));
}

#[test]
fn a_drag_along_the_strip_scrolls_both_copies_with_it() {
    let mut h = open(10_000, &[5, 9_000]);
    h.drag_at(at(&h, 2_000, 10_000));
    h.run_ok();
    for n in [4_000, 8_000, 3_000] {
        // Off the strip sideways too: the button is still down.
        let to = at(&h, n, 10_000) - egui::vec2(200.0, 0.0);
        h.hover_at(to);
        h.run_ok();
        let first = first_line(&h);
        let rows = (rect(&h, HERE).height() / 18.0) as usize;
        assert!((first..first + rows).contains(&n), "{n}: from {first}");
        let frame = drawn(&h).1;
        assert!(frame.expand(1.0).y_range().contains(to.y), "{n}: {frame:?}");
    }
    let end = at(&h, 3_000, 10_000);
    h.drop_at(end);
    h.run_ok();
    let stays = first_line(&h);
    h.hover_at(at(&h, 9_000, 10_000));
    h.run_ok();
    assert_eq!(first_line(&h), stays, "let go of");
}

/// One of a few points, let go of at once, is no click for that.
#[test]
fn a_short_drag_stays_where_it_was_let_go_of() {
    let mut h = open(30_000, &[5, 12_345]);
    let from = at(&h, 12_345, 30_000);
    h.drag_at(from);
    h.step();
    assert!(differs_in_view(&h, 12_345));
    let to = from + egui::vec2(0.0, 4.5);
    h.hover_at(to);
    h.step();
    h.step();
    let there = first_line(&h);
    assert!(there != 12_343, "it follows the pointer");
    h.drop_at(to);
    h.run_ok();
    assert_eq!(first_line(&h), there);
}

#[test]
fn turning_the_wheel_over_the_strip_scrolls_the_copies() {
    let mut h = open(10_000, &[5, 9_000]);
    let over = rect(&h, STRIP).center();
    wheel(&mut h, over, 0.0, -180.0);
    assert_eq!(first_line(&h), 11);
    wheel(&mut h, over, 0.0, 1_000.0);
    assert_eq!(first_line(&h), 1, "no further than the top");
}

#[test]
fn the_viewer_opens_at_the_first_difference() {
    let h = open(2_000, &[700, 1_900]);
    assert!(differs_in_view(&h, 700));
    // A little above it, as after the button.
    assert_eq!(first_line(&h), 698);
    // One that is on the first page is no reason to leave line 1.
    assert_eq!(first_line(&open(2_000, &[3, 700])), 1);
    // The last page is as far as it goes.
    let h = open(2_000, &[1_999]);
    assert!(differs_in_view(&h, 1_999));
    let next = h.get_by_label("Next difference");
    assert!(next.accesskit_node().is_disabled(), "it already shows");
}

#[test]
fn there_is_no_strip_where_all_lines_show_or_none_differs() {
    let all_show = open(10, &[3]);
    assert!(all_show.query_by_label(STRIP).is_none());
    // The same but for the line endings.
    let (here, _) = copies(2_000, &[]);
    let mut same = viewing(SIZE, &here, &here.replace('\n', "\r\n"));
    same.run_ok();
    assert!(same.query_by_label(STRIP).is_none());
    assert_eq!(upright_bars(&same).len(), 1);
}

/// The buttons and the sentence do and say what it does.
#[test]
fn the_strip_is_named_and_takes_no_stop_from_the_keyboard() {
    for size in [SIZE, SMALLEST, [550.0, 360.0]] {
        let (here, there) = copies(2_000, &[100, 700]);
        let mut h = viewing(size, &here, &there);
        h.run_ok();
        let strip = h.get_by_label(STRIP);
        let node = strip.accesskit_node();
        assert!(!node.data().supports_action(Action::Focus));
        assert!(!node.data().supports_action(Action::Click), "to where?");
        let (strip, there) = (strip.rect(), rect(&h, THERE));
        assert!(strip.left() > there.right() && strip.right() <= size[0] - 32.0);
    }
}
