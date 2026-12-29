use super::super::file_layout::tests::{lines, shown};
use super::super::file_panes::tests::{body, frame, wheel};
use super::*;
use crate::viewer::Shown;
use std::collections::BTreeSet;

fn two(shown: &Shown, wrap: bool) -> Two<'_> {
    Two {
        lines: lines(shown),
        names: ["a here", "a there"],
        in_order: false,
        whose: ["here", "there"],
        opened: 1,
        wrap,
    }
}

#[test]
fn turning_the_wheel_over_either_copy_scrolls_both() {
    let shown = shown(&body(1_000, "here"), &body(1_000, "there"));
    for wrap in [false, true] {
        let two = two(&shown, wrap);
        let ctx = egui::Context::default();
        let mut place = Place::default();
        let draw = |events, place: &mut Place| {
            frame(&ctx, events, |ui| {
                let (room, layout) = Room::new(ui, &two, 500.0, &BTreeSet::new());
                *place = side_by_side(ui, &two, *place, &room, &layout).place;
            });
        };
        draw(vec![], &mut place);
        draw(wheel(200.0), &mut place);
        let after_left = place.offset.y;
        assert!(after_left > 0.0, "{place:?}");
        draw(wheel(600.0), &mut place);
        assert!(place.offset.y > after_left, "{place:?}");
    }
}

/// Whether two copies of `lines` lines that start with `word` scroll
/// sideways, and up and down, in 800 points across and `tall` down.
fn bars(lines: usize, word: &str, tall: f32, wrap: bool) -> [bool; 2] {
    let copy = body(lines, word);
    let shown = shown(&copy, &copy);
    let ctx = egui::Context::default();
    // As the app has them: they take room.
    ctx.all_styles_mut(|s| s.spacing.scroll = egui::style::ScrollStyle::solid());
    let mut has = [false; 2];
    frame(&ctx, vec![], |ui| {
        let (room, layout) = Room::new(ui, &two(&shown, wrap), tall, &BTreeSet::new());
        assert_eq!(room.beside() > 0.0, room.down);
        assert_eq!(room.end() > 0.0, room.down);
        assert_eq!(room.side() > 0.5, room.across);
        assert_eq!(layout.pieces.len() > lines, wrap && word.len() > 100);
        has = [room.across, room.down];
    });
    has
}

#[test]
fn a_bar_is_there_only_where_the_lines_need_it() {
    let long = "x".repeat(200);
    let ten = 10.0 * ROW;
    for wrap in [false, true] {
        assert_eq!(bars(10, "short", ten, wrap), [false, false]);
        assert_eq!(bars(11, "short", ten, wrap), [false, true]);
    }
    assert_eq!(bars(10, &long, 2.0 * ten, false), [true, false]);
    // Below ten lines there is no room left for a bar that moves them
    // sideways, so they scroll down as well.
    assert_eq!(bars(10, &long, ten, false), [true, true]);
    // Lines that go on in the next row need more rows and no such bar.
    assert_eq!(bars(10, &long, 5.0 * ten, true), [false, false]);
    assert_eq!(bars(10, &long, 2.0 * ten, true), [false, true]);
}
