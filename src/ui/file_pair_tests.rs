use super::super::file_diffs::runs;
use super::super::file_panes::tests::{frame, text, wheel};
use super::*;
use crate::viewer::rows::align;
use std::time::Duration;

#[test]
fn turning_the_wheel_over_either_copy_scrolls_both() {
    let (left, right) = (text(1_000, "here"), text(1_000, "there"));
    let rows = align(&left.lines(), &right.lines(), Duration::from_secs(1));
    let two = Two {
        texts: [&left, &right],
        rows: &rows,
        runs: &runs(&rows),
        names: ["a here", "a there"],
        whose: ["here", "there"],
    };
    let ctx = egui::Context::default();
    let mut place = Place::default();
    let draw = |events, place: &mut Place| {
        frame(&ctx, events, |ui| {
            let room = Room::new(ui, &two, 500.0);
            *place = side_by_side(ui, &two, *place, &room);
        });
    };
    draw(vec![], &mut place);
    draw(wheel(200.0), &mut place);
    let after_left = place.offset.y;
    assert!(after_left > 0.0, "{place:?}");
    draw(wheel(600.0), &mut place);
    assert!(place.offset.y > after_left, "{place:?}");
}

/// Whether two copies of `lines` lines that start with `word` scroll
/// sideways, and up and down, in 800 points across and `tall` down.
fn bars(lines: usize, word: &str, tall: f32) -> [bool; 2] {
    let copy = text(lines, word);
    let ctx = egui::Context::default();
    // As the app has them: they take room.
    ctx.all_styles_mut(|s| s.spacing.scroll = egui::style::ScrollStyle::solid());
    let mut has = [false; 2];
    frame(&ctx, vec![], |ui| {
        let texts = [&copy, &copy];
        let rows = align(&copy.lines(), &copy.lines(), Duration::from_secs(1));
        let two = Two {
            texts,
            rows: &rows,
            runs: &[],
            names: ["a here", "a there"],
            whose: ["here", "there"],
        };
        let room = Room::new(ui, &two, tall);
        assert_eq!(room.beside() > 0.0, room.down);
        assert_eq!(room.end() > 0.0, room.down);
        has = [room.across, room.down];
    });
    has
}

#[test]
fn a_bar_is_there_only_where_the_lines_need_it() {
    let long = "x".repeat(200);
    let ten = 10.0 * ROW;
    assert_eq!(bars(10, "short", ten), [false, false]);
    assert_eq!(bars(11, "short", ten), [false, true]);
    assert_eq!(bars(10, &long, 2.0 * ten), [true, false]);
    // Below ten lines there is no room left for a bar that moves them
    // sideways, so they scroll down as well.
    assert_eq!(bars(10, &long, ten), [true, true]);
}
