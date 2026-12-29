//! What differs within a line: it stands out from the rest of its line, and
//! where the line is longer than its copy is wide, going to a difference
//! brings it into view sideways too. Without that the line reads the same
//! in both copies.

use crate::ui_support::viewer::{HERE, THERE, pane, rect, viewing, viewing_unwrapped, wheel};
use crate::ui_support::{SIZE, SMALLEST};
use egui::{Rect, Shape, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::ui::App;

type H = Harness<'static, App>;

/// Two copies of 300 lines of `wide` characters that differ only where
/// `at` says: in the line, from 1, and at the character, from 0.
fn copies(wide: usize, at: &[(usize, usize)]) -> (String, String) {
    let line = |n: usize| {
        let mut line = format!("line {n} {}", "and more ".repeat(wide / 9 + 1));
        line.truncate(wide);
        line
    };
    let here: Vec<String> = (1..=300).map(line).collect();
    let mut there = here.clone();
    for (n, char) in at {
        there[n - 1].replace_range(char..&(char + 1), "#");
    }
    (here.join("\n"), there.join("\n"))
}

fn open(size: [f32; 2], wide: usize, at: &[(usize, usize)]) -> H {
    let (here, there) = copies(wide, at);
    let mut h = viewing_unwrapped(size, &here, &there);
    h.run_ok();
    h
}

/// What stands out from the rest of its line in the copy called `pane`, as
/// far as it shows: a line's tint is as wide as its copy or wider.
fn parts(h: &H, name: &str) -> Vec<Rect> {
    let pane = pane(h, name).expand(0.5);
    let mut parts = Vec::new();
    for c in &h.output().shapes {
        if let Shape::Rect(r) = &c.shape
            && r.rect.height() == 18.0
            && r.fill != egui::Color32::TRANSPARENT
            && r.rect.width() < pane.width() - 1.0
        {
            let shows = r.rect.intersect(c.clip_rect);
            if shows.is_positive() && pane.contains_rect(shows) {
                parts.push(shows);
            }
        }
    }
    parts
}

/// Where the words `text` are painted in the copy called `pane`.
fn painted(h: &H, pane: &str, text: &str) -> Vec<Rect> {
    let pane = rect(h, pane).expand(0.5);
    let texts = h.output().shapes.iter().filter_map(|c| match &c.shape {
        Shape::Text(t) if t.galley.text() == text => {
            Some(t.visual_bounding_rect().intersect(c.clip_rect))
        }
        _ => None,
    });
    texts
        .filter(|r| r.is_positive() && pane.contains_rect(*r))
        .collect()
}

/// How far the text of the copies is scrolled sideways, by where that of
/// line `n` starts, and the numbers before it.
fn scrolled(h: &H, n: usize) -> f32 {
    let label = format!("Line {n}: line {n} ");
    let line = h.query_all_by_label_contains(&label);
    let left = line.map(|n| n.rect().left()).reduce(f32::min);
    rect(h, HERE).left() - left.expect("the line")
}

#[test]
fn a_change_far_to_the_right_shows_as_the_viewer_opens() {
    for size in [SIZE, SMALLEST, [600.0, 400.0], [450.0, 300.0]] {
        for char in [300, 1_000, 1_479] {
            let h = open(size, 1_480, &[(151, char)]);
            for pane in [HERE, THERE] {
                let said = format!("character {char} in {pane} at {size:?}");
                let [part] = parts(&h, pane)[..] else {
                    panic!("{said}: {:?}", parts(&h, pane))
                };
                // The word it is in, whole, with some of the line before it.
                assert!((6.0..40.0).contains(&part.width()), "{said}: {part:?}");
                assert_eq!(part.height(), 18.0, "{said}");
                let left = rect(&h, pane).left();
                assert!(part.left() > left + 60.0, "{said}: {part:?} {left}");
                // The number and the sign stay beside it.
                for beside in ["151", "~"] {
                    let at = painted(&h, pane, beside);
                    let [at] = at[..] else {
                        panic!("{said}: {beside} at {at:?}")
                    };
                    assert!(at.right() < left + 60.0, "{said}: {beside} at {at:?}");
                    assert!(part.y_range().contains(at.center().y), "{said}: {beside}");
                }
            }
        }
    }
}

#[test]
fn going_to_a_difference_brings_what_differs_into_view_sideways() {
    let far = [(11, 5), (100, 1_467), (151, 1_470), (250, 3)];
    let mut h = open(SIZE, 1_480, &far);
    let shows = |h: &H, n: usize| {
        for pane in [HERE, THERE] {
            let number = painted(h, pane, &n.to_string())[0].center().y;
            let part = parts(h, pane)
                .into_iter()
                .find(|p| p.y_range().contains(number));
            let part = part.unwrap_or_else(|| panic!("line {n} in {pane}"));
            assert!(part.width() > 6.0, "line {n} in {pane}: {part:?}");
        }
    };
    let press = |h: &mut H, button: &str| {
        h.get_by_label(button).click();
        h.run_ok();
    };
    shows(&h, 11);
    let start = scrolled(&h, 12);
    press(&mut h, "Next difference");
    shows(&h, 100);
    let far = scrolled(&h, 101);
    assert!(far > start + 1_000.0, "{far}");
    // What shows as it is stays where it is.
    press(&mut h, "Next difference");
    shows(&h, 151);
    assert_eq!(scrolled(&h, 152), far);
    // Back to the start for one that shows there.
    press(&mut h, "Next difference");
    shows(&h, 250);
    assert_eq!(scrolled(&h, 251), start);
    press(&mut h, "Previous difference");
    shows(&h, 151);
    // A press on the strip goes there just the same.
    press(&mut h, "Next difference");
    let strip = rect(&h, "Where the copies differ").shrink(2.0);
    let mark = strip.center_top() + vec2(0.0, 99.5 / 300.0 * strip.height());
    h.drag_at(mark);
    h.run_ok();
    h.drop_at(mark);
    h.run_ok();
    shows(&h, 100);
}

/// The wheel and the keys go anywhere; only the buttons and the strip bring
/// a difference into view.
#[test]
fn scrolling_away_from_a_change_is_left_alone() {
    let mut h = open(SIZE, 1_480, &[(11, 1_000), (250, 3)]);
    let at = rect(&h, HERE).center();
    let before = scrolled(&h, 12);
    wheel(&mut h, at, 300.0, 0.0);
    let after = scrolled(&h, 12);
    assert!((after - before + 300.0).abs() < 1.0, "{before} {after}");
    wheel(&mut h, at, 0.0, -90.0);
    assert_eq!(scrolled(&h, 17), after);
}

#[test]
fn what_differs_in_a_line_stands_out_from_the_rest_of_it() {
    let here = "every second evening\nsame\nseeds and twine\nold\nonly here\nsame";
    let there = "every fourth evening\nsame\nseeds twine\nnew\nsame";
    let mut h = viewing(SIZE, here, there);
    h.run_ok();
    let line = |h: &H, label: &str| rect(h, label);
    let char = line(&h, "Line 1, changed: every second evening").width() / 20.0;
    for (pane, first, more) in [
        (
            HERE,
            "Line 1, changed: every second evening",
            "Line 3, changed: seeds and twine",
        ),
        (
            THERE,
            "Line 1, changed: every fourth evening",
            "Line 3, changed: seeds twine",
        ),
    ] {
        let parts = parts(&h, pane);
        // None for a line that is all otherwise, or that one copy has.
        let [a, b] = parts[..] else {
            panic!("{pane}: {parts:?}")
        };
        let (l, m) = (line(&h, first), line(&h, more));
        assert!(
            (a.left() - l.left() - 6.0 * char).abs() < 1.0,
            "{a:?} {l:?}"
        );
        assert!((a.width() - 6.0 * char).abs() < 1.0, "{a:?}");
        assert!(a.y_range().contains(l.center().y));
        // Where words are missing, a thin line in the blank there says so.
        let (wide, at) = match pane {
            HERE => (3.0 * char, 7.5),
            _ => (2.0, 5.5),
        };
        assert!((b.width() - wide).abs() < 1.0, "{pane}: {b:?}");
        let middle = b.center().x - m.left();
        assert!((middle - at * char).abs() < 1.0, "{b:?} {m:?}");
    }
}
