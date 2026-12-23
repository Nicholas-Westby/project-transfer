//! The viewer scrolls in one place: one bar moves both copies, and what is
//! around them stays where it is.

use crate::ui_support::a11y::{dialogs, name, nodes, upright_bars};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, SMALLEST, build, sample_preview};
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, MouseWheelUnit, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::TransferState;
use project_transfer::net::FilePart;
use project_transfer::ui::App;
use project_transfer::viewer::{Copies, FileAsk, FileView, Shown};
use std::path::PathBuf;
use std::sync::Arc;

type H = Harness<'static, App>;

/// The usual window and the smallest, then both with text at 150% and at
/// 200%.
const SIZES: [[f32; 2]; 6] = [
    SIZE,
    SMALLEST,
    [733.0, 480.0],
    [600.0, 400.0],
    [550.0, 360.0],
    [450.0, 300.0],
];
const HERE: &str = "README.md here";
const THERE: &str = "README.md on Desktop Swift Heron";

fn id(n: u128) -> uuid::Uuid {
    uuid::Uuid::from_u128(n)
}

/// `lines` lines, each `wide` characters or so.
fn text(lines: usize, wide: usize) -> Vec<String> {
    let more = "and more ".repeat(wide / 9);
    (1..=lines).map(|n| format!("line {n} {more}")).collect()
}

/// The viewer in a window of `size`, whose line is unticked, as the
/// preview leaves a file that is newer there.
fn open(size: [f32; 2], view: FileView) -> H {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    let mut h = build(fake.clone(), Box::new(NoPicker), size, 1.0, false);
    h.run_ok();
    fake.update(|s| s.file_view = Some(view));
    h
}

fn view(here: &str, there: &str) -> FileView {
    let part = |t: &str| {
        Some(Ok(FilePart {
            size: t.len() as u64,
            mtime_ms: 0,
            bytes: t.as_bytes().to_vec(),
        }))
    };
    FileView {
        ask: FileAsk {
            peer: id(2),
            project: id(10),
            folder: id(20),
            local_root: PathBuf::from("/Users/jdoe/Dev/garden-planner/app"),
            rel: "README.md".into(),
            copies: Copies::Both,
        },
        opened: 1,
        shown: Some(Arc::new(Shown::build(part(here), part(there)))),
    }
}

/// The viewer in a window of `size` over two copies.
pub fn viewing(size: [f32; 2], here: &str, there: &str) -> H {
    open(size, view(here, there))
}

/// The viewer over a file only this computer has.
fn viewing_one(size: [f32; 2], here: &str) -> H {
    let mut only = view(here, here);
    only.ask.copies = Copies::Here;
    let mut shown = Shown::clone(only.shown.as_ref().unwrap());
    (shown.there, shown.rows, shown.alike) = (None, Vec::new(), None);
    only.shown = Some(Arc::new(shown));
    open(size, only)
}

/// Copies whose viewer has as much around its panes as there can be: line
/// endings that differ too, and more differences than the sentence names.
fn full(lines: usize, wide: usize) -> (String, String) {
    let here = text(lines, wide);
    let mut there = here.clone();
    for n in (5..lines).step_by(9) {
        there[n] = format!("now {n}");
    }
    (here.join("\n"), there.join("\r\n"))
}

fn plain(lines: usize, wide: usize) -> (String, String) {
    let here = text(lines, wide);
    let mut there = here.clone();
    there[lines / 2] = "changed".into();
    (here.join("\n"), there.join("\n"))
}

fn rect(h: &H, label: &str) -> Rect {
    h.get_by_label(label).rect()
}

/// The bars that scroll the sheet, or a part of it, sideways.
fn level_bars(h: &H) -> Vec<Rect> {
    let sheet = dialogs(h).pop().expect("a sheet");
    let bars = nodes(h).into_iter().filter(|n| {
        let a = n.accesskit_node();
        a.role() == Role::ScrollBar && a.is_descendant_of(&sheet.accesskit_node())
    });
    let bars = bars.map(|n| n.rect());
    bars.filter(|r| r.width() > r.height()).collect()
}

#[test]
fn one_bar_moves_both_copies_and_nothing_around_them_scrolls() {
    for size in SIZES {
        for (what, (here, there)) in [
            ("full", full(300, 0)),
            ("plain", plain(300, 0)),
            ("wide", full(300, 400)),
        ] {
            let mut h = viewing(size, &here, &there);
            h.run_ok();
            let said = format!("{what} at {size:?}");
            let mut bars = upright_bars(&h);
            // In a short window what is said over the copies has its own.
            bars.retain(|b| b.top() >= rect(&h, HERE).top());
            assert_eq!(bars.len(), 1, "{said}: {bars:?}");
            // At the right of both copies, and as tall as they are.
            let (a, b) = (rect(&h, HERE), rect(&h, THERE));
            assert!(
                a.right() <= b.left() && b.right() <= bars[0].left(),
                "{said}"
            );
            assert!((bars[0].height() - a.height()).abs() < 1.0, "{said}");
            assert_eq!(a.y_range(), b.y_range(), "{said}");
            assert!((a.width() - b.width()).abs() < 1.0, "{said}: {a:?} {b:?}");
            let level = level_bars(&h);
            assert_eq!(level.len(), usize::from(what == "wide"), "{said}");
            if let [bar] = &level[..] {
                assert!(
                    bar.left() <= a.left() && bar.right() >= b.right() - 1.0,
                    "{said}"
                );
            }
        }
    }
}

#[test]
fn the_copies_get_all_the_room_the_rest_leaves() {
    for size in SIZES {
        let (here, there) = full(300, 400);
        let mut h = viewing(size, &here, &there);
        h.run_ok();
        let (pane, close) = (rect(&h, HERE), rect(&h, "Close"));
        assert!(close.bottom() < size[1], "{size:?}: {close:?}");
        let between = close.top() - pane.bottom();
        assert!((0.0..60.0).contains(&between), "{size:?}: {between}");
        // Lines enough to read by, also in the shortest window.
        let least = if size[1] > 300.0 { 4.0 } else { 2.0 };
        assert!(pane.height() >= least * 18.0, "{size:?}: {pane:?}");
    }
}

/// In a window too short for all of it, what is said over the copies
/// scrolls by itself, and the keyboard reaches it.
#[test]
fn what_is_said_over_the_copies_scrolls_beside_them_and_not_around() {
    let about = "About these copies";
    let (here, there) = full(300, 400);
    let mut h = viewing(SIZE, &here, &there);
    h.run_ok();
    assert!(h.query_by_label(about).is_none(), "all of it shows");
    for size in &SIZES[3..] {
        let mut h = viewing(*size, &here, &there);
        h.run_ok();
        let (over, pane) = (rect(&h, about), rect(&h, HERE));
        assert!(over.bottom() <= pane.top(), "{size:?}: {over:?} {pane:?}");
        let next = rect(&h, "Next difference");
        assert!(over.bottom() <= next.top() && next.bottom() <= pane.top());
        let last = |h: &H| rect(h, "Stays as it is").bottom() <= rect(h, about).bottom() + 1.0;
        h.get_by_label(about).focus();
        h.run_ok();
        assert!(!last(&h), "{size:?}: more of it than shows");
        h.key_press(Key::End);
        h.run_ok();
        assert!(last(&h), "{size:?}: its end shows");
    }
}

fn wheel(h: &mut H, pos: Pos2, x: f32, y: f32) {
    h.input_mut().events.extend([
        Event::PointerMoved(pos),
        Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(x, y),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        },
    ]);
    h.run_ok();
}

/// Where the words of line `n` start in each copy; they are 40 lines.
fn starts(h: &H, n: usize) -> Vec<f32> {
    let label = format!("Line {n}: line {n} {}", "and more ".repeat(44));
    let all = h.query_all_by_label(&label);
    all.map(|n| n.rect().left()).collect()
}

#[test]
fn turning_the_wheel_over_either_copy_moves_both_each_way() {
    let same = text(200, 400).join("\n");
    let there = format!("{same}\nmore");
    let mut h = viewing(SIZE, &same, &there);
    h.run_ok();
    let before = starts(&h, 1);
    assert_eq!(before.len(), 2);
    for (n, name) in [HERE, THERE].into_iter().enumerate() {
        let at = rect(&h, name).center();
        wheel(&mut h, at, -50.0, 0.0);
        let after = starts(&h, 1);
        let by = (n + 1) as f32 * -50.0;
        assert_eq!(after, [before[0] + by, before[1] + by], "{name}");
    }
    let at = rect(&h, THERE).center();
    wheel(&mut h, at, 0.0, -1000.0);
    assert!(starts(&h, 1).is_empty());
    assert_eq!(starts(&h, 60).len(), 2);
    // As far as it goes, the end of a line shows in both.
    h.get_by_label(HERE).focus();
    h.run_ok();
    for _ in 0..200 {
        h.key_press(Key::ArrowRight);
    }
    h.run_ok();
    let label = format!("Line 60: line 60 {}", "and more ".repeat(44));
    let line = h.get_all_by_label(&label);
    let ends: Vec<f32> = line.map(|n| n.rect().right()).collect();
    let (a, b) = (rect(&h, HERE), rect(&h, THERE));
    assert!(ends[0] <= a.right() && ends[1] <= b.right(), "{ends:?}");
}

/// A screen reader is told where a text is: scrolled sideways, it is where
/// it was.
#[test]
fn a_copy_scrolled_sideways_stays_where_it_is() {
    let long = text(50, 400).join("\n");
    let two = viewing(SIZE, &long, &plain(50, 400).1);
    let one = viewing_one(SIZE, &long);
    for mut h in [two, one] {
        h.run_ok();
        h.get_by_label(HERE).focus();
        h.run_ok();
        let before = rect(&h, HERE);
        for _ in 0..60 {
            h.key_press(Key::ArrowRight);
        }
        h.run_ok();
        assert_eq!(rect(&h, HERE), before);
    }
}

#[test]
fn next_difference_is_off_once_the_last_one_shows() {
    let (here, there) = plain(300, 20);
    let mut there: Vec<&str> = there.lines().collect();
    there[297] = "changed too";
    let mut h = viewing(SIZE, &here, &there.join("\n"));
    h.run_ok();
    let off = |h: &H| {
        let next = h.get_by_role_and_label(Role::Button, "Next difference");
        next.accesskit_node().is_disabled()
    };
    for _ in 0..2 {
        assert!(!off(&h));
        h.get_by_label("Next difference").click();
        h.run_ok();
    }
    h.get_by_label("Line 298, changed: changed too");
    assert!(off(&h));
}

/// Not only as far as the longest line goes.
#[test]
fn a_line_that_differs_is_tinted_to_the_edge_of_its_copy() {
    let (here, there) = plain(10, 0);
    let mut h = viewing(SIZE, &here, &there);
    h.run_ok();
    let line = rect(&h, "Line 6, changed: changed").center().y;
    let shapes = h.output().shapes.iter();
    let bands: Vec<Rect> = shapes
        .filter_map(|c| match &c.shape {
            egui::Shape::Rect(r) if r.rect.height() == 18.0 => Some(r.rect),
            _ => None,
        })
        .filter(|r| r.y_range().contains(line))
        .collect();
    let [a, b] = bands[..] else {
        panic!("{bands:?}")
    };
    let sheet = rect(&h, "Include this file in the push").left()..=rect(&h, "Close").right();
    assert!((a.left() - sheet.start()).abs() < 1.0, "{a:?}");
    assert!((b.left() - a.right() - 8.0).abs() < 1.0, "{a:?} {b:?}");
    assert!((b.right() - sheet.end()).abs() < 1.0, "{b:?}");
}

/// With all lines in sight there is no difference to go on to.
#[test]
fn the_keyboard_starts_on_a_control_that_is_on() {
    for (lines, first) in [
        (10, "Include this file in the push"),
        (300, "Next difference"),
    ] {
        let (here, there) = plain(lines, 0);
        let mut h = viewing(SIZE, &here, &there);
        h.run_ok();
        let all = nodes(&h).into_iter();
        let on: Vec<String> = all
            .filter(|n| n.accesskit_node().is_focused())
            .map(|n| name(&n))
            .collect();
        assert_eq!(on, [first], "{lines} lines");
        assert!(!h.get_by_label(first).accesskit_node().is_disabled());
    }
}

/// Lines never run from one copy into the other.
#[test]
fn a_long_line_stops_at_the_edge_of_its_copy() {
    let (here, there) = plain(50, 400);
    let mut h = viewing(SIZE, &here, &there);
    h.run_ok();
    let (a, b) = (rect(&h, HERE), rect(&h, THERE));
    let mut drawn = 0;
    for c in &h.output().shapes {
        if let egui::Shape::Text(t) = &c.shape
            && t.galley.text().contains("and more")
            && t.galley.text().starts_with("line ")
        {
            let shows = c.clip_rect.intersect(t.visual_bounding_rect());
            let inside = [a, b].iter().any(|r| r.expand(1.0).contains_rect(shows));
            assert!(
                inside || !shows.is_positive(),
                "{shows:?} in {a:?} or {b:?}"
            );
            drawn += 1;
        }
    }
    assert!(drawn > 20, "{drawn}");
}

/// The room for the panes is worked out before anyone sees them.
#[test]
fn no_frame_shows_the_viewer_half_laid_out() {
    for size in [SIZE, SMALLEST] {
        let (here, there) = full(300, 400);
        let mut h = viewing(size, &here, &there);
        let mut seen = Vec::new();
        for _ in 0..8 {
            h.step();
            if let Some(close) = h.query_by_label("Close") {
                seen.push((close.rect(), rect(&h, HERE), upright_bars(&h)));
            }
        }
        let last = seen.last().expect("the viewer shows").clone();
        // The sheet is unseen in its first frame, and has no bars there.
        for (n, frame) in seen.iter().enumerate().skip(1) {
            assert_eq!(*frame, last, "{size:?}: frame {n}");
        }
    }
}
