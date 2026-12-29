//! A line longer than its copy is wide goes on in the next row, in both
//! copies at the same place, so that what changed in it is in sight and
//! faces what it was.

use crate::ui_support::a11y::{focused_name, name as label};
use crate::ui_support::viewer::{H, HERE, THERE, pane, reading, rect, viewing};
use crate::ui_support::{SIZE, SMALLEST};
use egui::accesskit::Role;
use egui::{Key, Rect};
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;

/// A line of `words` numbered words, of which those `changed` are others.
fn line(words: usize, changed: &[usize]) -> String {
    let word = |n: usize| match changed.contains(&n) {
        true => format!("NEW{n:04}"),
        false => format!("word{n:04}"),
    };
    (0..words).map(word).collect::<Vec<_>>().join(" ")
}

/// Two copies of three lines, whose second is a long one.
fn copies(words: usize, changed: &[usize]) -> (String, String) {
    let of = |changed: &[usize]| format!("# Beds\n{}\nThe end", line(words, changed));
    (of(&[]), of(changed))
}

fn open(size: [f32; 2], words: usize, changed: &[usize]) -> H {
    let (here, there) = copies(words, changed);
    let mut h = viewing(size, &here, &there);
    h.run_ok();
    h
}

/// Where the row of the copy called `name` is that shows `text`.
fn row(h: &H, name: &str, text: &str) -> Rect {
    let pane = pane(h, name).expand(1.0);
    let rows = h.query_all_by_label_contains(text).map(|n| n.rect());
    let mut rows: Vec<Rect> = rows.filter(|r| pane.contains(r.left_center())).collect();
    // The count beside the buttons tells of the change too.
    rows.retain(|r| r.height() < 19.0);
    let [row] = rows[..] else {
        let all = h.query_all_by_label_contains("Line 2");
        let all: Vec<_> = all.map(|n| (label(&n), n.rect())).collect();
        panic!("{text} in {name} at {pane:?}: {rows:?} of {all:#?}")
    };
    row
}

fn press(h: &mut H, button: &str) {
    h.get_by_label(button).click();
    h.run_ok();
}

#[test]
fn what_changed_in_a_long_line_faces_what_it_was() {
    for size in [SIZE, SMALLEST, [600.0, 400.0], [450.0, 300.0]] {
        let h = open(size, 60, &[30]);
        let (was, now) = (row(&h, HERE, "word0030"), row(&h, THERE, "NEW0030"));
        assert_eq!(was.top(), now.top(), "{size:?}");
        // All of a row shows.
        for (name, row) in [(HERE, was), (THERE, now)] {
            let pane = pane(&h, name);
            assert!(row.right() <= pane.right() + 1.0, "{size:?}: {row:?}");
        }
        // It is told what is new in it, and the row says which line it is of.
        let all = h.query_all_by_label_contains("NEW0030 ");
        let mut all = all.filter(|n| n.accesskit_node().role() == Role::Label);
        let changed = all.next().expect("the changed row");
        let node = changed.accesskit_node();
        assert_eq!(node.data().description(), Some("Differs: NEW0030"));
        assert!(label(&changed).starts_with("Line 2"), "{size:?}");
    }
}

/// More words early in one of them don't take the rest out of step.
#[test]
fn what_stays_the_same_stays_side_by_side() {
    let (here, there) = (line(40, &[]), line(40, &[]));
    let there = there.replacen(
        " ",
        " and a good many more words than it had here before ",
        1,
    );
    let mut h = viewing(SIZE, &here, &there);
    h.run_ok();
    for n in [10, 20, 39] {
        let word = format!("word{n:04}");
        let (a, b) = (row(&h, HERE, &word), row(&h, THERE, &word));
        assert_eq!(a.top(), b.top(), "{word}");
        assert_eq!(a.width(), b.width(), "{word}");
    }
}

#[test]
fn the_places_of_a_long_line_are_gone_through_one_by_one() {
    let mut h = open(SIZE, 400, &[3, 200, 395]);
    h.get_by_label_contains("3 differences: line 2 (3 places).");
    for (at, n) in [(1, 3), (2, 200), (3, 395)] {
        let count = format!("{at} of 3. Line 2: “word{n:04}” here, “NEW{n:04}”");
        h.get_by_label_contains(&count);
        let row = row(&h, THERE, &format!("NEW{n:04} "));
        assert!(pane(&h, THERE).expand(1.0).contains_rect(row), "{n}");
        if at < 3 {
            press(&mut h, "Next difference");
        }
    }
    press(&mut h, "Previous difference");
    h.get_by_label_contains("2 of 3. ");
}

/// Folded, it isn't far up, and it has the line's number.
#[test]
fn a_change_far_into_a_line_shows_with_the_start_of_the_line() {
    let (here, there) = (line(400, &[]), line(400, &[200]));
    let before = "bed\n".repeat(300);
    let [here, there] = [here, there].map(|l| format!("{before}{l}\n{before}"));
    let mut h = viewing(SIZE, &here, &there);
    h.run_ok();
    let pane = pane(&h, THERE).expand(1.0);
    for text in ["Line 301: word0000", "NEW0200 "] {
        assert!(pane.contains_rect(row(&h, THERE, text)), "{text}");
    }
}

/// The row over it says how much that is, opens it and shuts it, and keeps
/// the keyboard.
#[test]
fn a_long_stretch_that_is_the_same_is_folded_until_it_is_opened() {
    let mut h = open(SIZE, 400, &[3, 200]);
    let first = " characters the same in line 2";
    let fold = |h: &H| {
        let all = h.query_all_by_role(Role::Button);
        let mut all = all.filter(|n| n.accesskit_node().label().unwrap().ends_with(first));
        let fold = all.next().expect("a fold");
        (fold.rect(), fold.accesskit_node().data().is_expanded())
    };
    let (at, open) = fold(&h);
    assert_eq!(open, Some(false));
    assert!(h.query_by_label_contains("word0050").is_none());
    // Both copies say so, side by side.
    let said: Vec<Rect> = h
        .query_all_by_label_contains(first)
        .map(|n| n.rect())
        .collect();
    assert!(said.len() >= 2 && said.iter().any(|r| r.left() > at.right()));
    let name = |h: &H| focused_name(h);
    while !name(&h).ends_with(first) {
        h.key_press(Key::Tab);
        h.run_ok();
        assert_ne!(name(&h), "Close", "past it");
    }
    h.key_press(Key::Enter);
    h.run_ok();
    assert_eq!(fold(&h), (at, Some(true)));
    assert!(name(&h).ends_with(first), "{}", name(&h));
    row(&h, HERE, "word0050");
    h.key_press(Key::Space);
    h.run_ok();
    assert_eq!(fold(&h), (at, Some(false)));
    assert!(h.query_by_label_contains("word0050").is_none());
    assert!(name(&h).ends_with(first), "{}", name(&h));
}

#[test]
fn lines_can_be_kept_on_one_row_each_and_the_same_place_stays_in_view() {
    let (here, there) = copies(400, &[3, 200, 395]);
    let (file, mut h) = reading(SIZE, &here, &there);
    file.both();
    h.run_ok();
    press(&mut h, "Next difference");
    press(&mut h, "Wrap lines");
    assert_eq!(file.asked(), [Action::WrapLines(false)]);
    for wrap in [false, true, false] {
        file.wraps(wrap);
        h.run_ok();
        h.get_by_label_contains("2 of 3. ");
        // What differs is in sight, not only the start of its line.
        let shown = h.output().shapes.iter().filter(|c| match &c.shape {
            egui::Shape::Rect(r) => {
                let part = r.rect.intersect(c.clip_rect);
                r.rect.height() == 18.0 && (40.0..70.0).contains(&part.width())
            }
            _ => false,
        });
        assert!(shown.count() >= 2, "{wrap}");
        let on = h.get_by_label("Wrap lines").accesskit_node().toggled();
        assert_eq!(on, Some(wrap.into()));
    }
}

/// The row ends in "…" before it, which shows nothing of what differs.
#[test]
fn what_differs_past_the_end_of_a_row_is_told_until_lines_wrap() {
    let cut = "Tick Wrap lines to see what differs further on.";
    for size in [SIZE, SMALLEST, [450.0, 300.0]] {
        for (changed, past) in [([3, 395], true), ([3, 200], false)] {
            let (here, there) = copies(400, &changed);
            let (file, mut h) = reading(size, &here, &there);
            file.both();
            for wrap in [false, true] {
                file.wraps(wrap);
                h.run_ok();
                let told = h.query_by_label_contains(cut).is_some();
                assert_eq!(told, past && !wrap, "{size:?} {changed:?} {wrap}");
            }
        }
    }
}

/// As its user makes the window narrower or wider.
#[test]
fn a_difference_stays_in_view_in_another_width() {
    let mut h = open(SIZE, 400, &[3, 200, 395]);
    press(&mut h, "Next difference");
    for size in [SMALLEST, [600.0, 400.0], SIZE, [450.0, 300.0], SMALLEST] {
        h.set_size(size.into());
        h.run_ok();
        h.get_by_label_contains("2 of 3. ");
        let row = row(&h, THERE, "NEW0200 ");
        let pane = pane(&h, THERE).expand(1.0);
        assert!(pane.contains_rect(row), "{size:?}: {row:?} {pane:?}");
        assert!(rect(&h, "Close").bottom() < size[1]);
    }
}
