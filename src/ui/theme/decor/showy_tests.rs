//! The showy looks: each draws in the list and the project view, says how
//! strong what it draws behind text is and makes it once for each size and
//! density (on whole pixels: `grid_tests`).

use super::super::{Look, ThemeChoice, apply, look};
use super::tests::{DENSITIES, frame, run};
use super::{Part, cache, strongest};
use egui::epaint::{RectShape, Shape};
use egui::{Context, Margin, Rect, Sense, Theme, pos2, vec2};

/// The themes whose looks draw besides their colours.
pub(super) fn showy() -> Vec<ThemeChoice> {
    let draws = |c: &ThemeChoice| Look::of(*c, Theme::Dark).draws();
    ThemeChoice::ALL.into_iter().filter(draws).collect()
}
pub(super) const PARTS: [Part; 5] = [Part::Bar, Part::Strip, Part::List, Part::Main, Part::Sheet];
/// Text zoomed to 150 or 200 percent multiplies the density the drawing
/// sees: 1.25x at 150, 1.25x at 200, 2x at 200.
pub(super) const ZOOMED: [f32; 3] = [1.875, 2.5, 4.0];

pub(super) fn flatten(shape: Shape, into: &mut Vec<Shape>) {
    match shape {
        Shape::Vec(v) => v.into_iter().for_each(|s| flatten(s, into)),
        Shape::Noop => {}
        s => into.push(s),
    }
}

/// What the look shown draws in and round `part` at `rect`: the part's
/// backdrop, and round a filled button, the shown project's row, a
/// heading, a sheet's title and the control the keyboard is on in it. The
/// stand-ins draw nothing themselves, so every shape is the look's.
pub(super) fn drawing(ctx: &Context, part: Part, rect: Rect) -> Vec<Shape> {
    let out = run(ctx, |ui| {
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        super::part(&mut ui, part, Margin::ZERO, |ui| {
            let at = super::reserve(ui);
            let title = ui.allocate_response(vec2(160.0, 26.0), Sense::hover());
            super::title(ui, title.rect);
            let button = ui.allocate_response(vec2(120.0, 30.0), Sense::click());
            button.request_focus();
            super::under_button(ui, at, button.rect);
            let at = super::reserve(ui);
            let row = ui.allocate_response(vec2(200.0, 30.0), Sense::click());
            super::shown_row(ui, at, row.rect);
            let at = super::reserve(ui);
            let heading = ui.allocate_response(vec2(80.0, 18.0), Sense::hover());
            super::heading(ui, at, heading.rect);
        });
        super::finish(ui.ctx());
    });
    let mut all = Vec::new();
    for clipped in out.shapes {
        flatten(clipped.shape, &mut all);
    }
    all
}

#[test]
fn every_showy_look_draws_in_the_list_and_the_project_view() {
    let ctx = Context::default();
    let rect = Rect::from_min_size(pos2(20.0, 40.0), vec2(600.0, 400.0));
    for choice in showy() {
        apply(&ctx, choice);
        frame(&ctx);
        assert!(look(&ctx).draws(), "{choice:?} draws nothing");
        for part in [Part::List, Part::Main] {
            assert!(
                !drawing(&ctx, part, rect).is_empty(),
                "{choice:?} draws nothing in {part:?}"
            );
        }
    }
}

/// The project list keeps room above and below its rows for what a look
/// draws round the shown one, or the drawing round its first row would be
/// cut. A glow's blur may be cut there; an edge may not.
#[test]
fn what_is_drawn_round_the_shown_row_fits_the_room_the_list_keeps() {
    let ctx = Context::default();
    for (choice, ppp) in showy().into_iter().flat_map(|c| DENSITIES.map(|d| (c, d))) {
        apply(&ctx, choice);
        ctx.set_pixels_per_point(ppp);
        frame(&ctx);
        // Half a pixel more, as edges snap to whole pixels.
        let room = f32::from(super::super::form(&ctx).row_room) + 0.5 / ppp;
        let mut row = Rect::NOTHING;
        let out = run(&ctx, |ui| {
            let at = super::reserve(ui);
            row = ui.allocate_response(vec2(200.0, 30.0), Sense::click()).rect;
            super::shown_row(ui, at, row);
        });
        let mut all = Vec::new();
        out.shapes
            .into_iter()
            .for_each(|c| flatten(c.shape, &mut all));
        for shape in all {
            let edge = match &shape {
                Shape::Rect(r) => RectShape {
                    blur_width: 0.0,
                    ..r.clone()
                }
                .visual_bounding_rect(),
                s => s.visual_bounding_rect(),
            };
            let (above, below) = (row.top() - edge.top(), edge.bottom() - row.bottom());
            assert!(
                above <= room && below <= room,
                "{choice:?} at {ppp}x draws {above} above the shown row and {below} below, in {room} kept"
            );
        }
    }
}

/// A sheet's scallops are a texture as wide as the sheet, which at a high
/// density is wider than a texture may be (egui asserts it is not): they
/// go in pieces.
#[test]
fn a_wide_sheet_at_a_high_density_keeps_its_textures_within_bounds() {
    let ctx = Context::default();
    apply(&ctx, ThemeChoice::Cartoon);
    ctx.set_pixels_per_point(4.0);
    frame(&ctx);
    let wide = Rect::from_min_size(pos2(10.0, 10.0), vec2(1000.0, 300.0));
    let made = cache::made(&ctx);
    run(&ctx, |ui| {
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(wide));
        super::part(&mut ui, Part::Sheet, Margin::ZERO, |ui| {
            let title = ui.allocate_response(vec2(1000.0, 26.0), Sense::hover());
            super::title(ui, title.rect);
        });
    });
    assert_eq!(cache::made(&ctx), made + 2, "4000 pixels in two pieces");
}

/// The looks that put nothing behind text but the palette's own fills,
/// which the contrast test holds as fills.
const ONLY_FILLS: [Look; 1] = [Look::Cartoon];

#[test]
fn a_look_that_draws_behind_text_says_how_strong_it_is() {
    for choice in showy() {
        let look = Look::of(choice, Theme::Dark);
        let says = !strongest(look).is_empty();
        assert_eq!(says, !ONLY_FILLS.contains(&look), "{choice:?}");
    }
}

#[test]
fn a_look_makes_its_drawing_once_for_each_size_and_density() {
    let ctx = Context::default();
    let rect = Rect::from_min_size(pos2(20.0, 40.0), vec2(600.0, 400.0));
    for choice in showy() {
        apply(&ctx, choice);
        for ppp in [1.0, 2.0] {
            ctx.set_pixels_per_point(ppp);
            frame(&ctx);
            let all = || PARTS.map(|part| drawing(&ctx, part, rect).len());
            let first = all();
            let made = cache::made(&ctx);
            for _ in 0..3 {
                assert_eq!(all(), first, "{choice:?} at {ppp}x drew another thing");
            }
            assert_eq!(
                cache::made(&ctx),
                made,
                "{choice:?} at {ppp}x made its drawing again"
            );
        }
    }
}
