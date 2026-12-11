//! Denim: indigo cloth. A diagonal twill over every part, light ribs and
//! dark; gold-orange stitching, two rows of dashes, just inside the edges
//! of the project view and of sheets, along the foot of the session bar,
//! the top of the activity strip and under section headings; copper
//! rivets at the project view's corners and at a sheet's top corners; a
//! plain leather patch, stitched round, behind a sheet's title; the shown
//! project a patch stitched on along its top and foot. No brand's patch,
//! logo or tab.
//!
//! The twill lies under text, so its light ribs are faint by rule
//! (`strongest`); its dark ribs only add to the contrast of the light
//! text. Stitches are a tile of dashes in whole pixels, all the rows of a
//! part one mesh, and lie in margins and rooms kept for them; the patch is
//! the palette's title band, which the contrast test holds as a fill.

use super::super::Palette;
use super::brush::{hash, seed, tessellated};
use super::{Part, cache, pixels};
use crate::ui::theme::contrast::over;
use crate::ui::theme::{Look, visuals};
use egui::epaint::{Mesh, RectShape};
use egui::{
    Color32, ColorImage, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2,
    vec2,
};
use stitches::{across, down, edged, sewn};

#[path = "denim_stitches.rs"]
mod stitches;

/// The room the session bar keeps along its foot for its row of stitches.
pub const BAR_ROOM: i8 = 6;
/// Room kept under a sheet's title for the patch behind it.
pub const TITLE_ROOM: f32 = 6.0;
const LOOK: Look = Look::Denim;
/// The twill's light ribs, and how strong they and its dark ones are.
const THREAD: Color32 = Color32::from_rgb(0x9D, 0xB8, 0xE6);
const LIGHT: f32 = 0.075;
const SHADOW: f32 = 0.12;
/// How far apart the twill's ribs are, in points.
const RIB: f32 = 3.0;
/// A tile of twill is this many ribs across, so the ribs vary.
const RIBS: usize = 12;
const GOLD: Color32 = Color32::from_rgb(0xE6, 0xA0, 0x55);
/// A stitch: its dash and the gap after it, and the thread's thickness.
const DASH: f32 = 5.0;
const GAP: f32 = 3.0;
const THICK: f32 = 1.5;
/// How far in from an edge each row of stitches runs.
const ROWS: [f32; 2] = [4.0, 9.0];
const COPPER: Color32 = Color32::from_rgb(0xB8, 0x73, 0x33);
const COPPER_LIGHT: Color32 = Color32::from_rgb(0xEA, 0xB4, 0x7C);
const LEATHER_EDGE: Color32 = Color32::from_rgb(0x2E, 0x1D, 0x12);

fn faded(c: Color32, t: f32) -> Color32 {
    c.gamma_multiply(t)
}

/// What the look draws for `part`, filling `rect`; `title` is where a
/// sheet's title is.
pub fn part(
    part: Part,
    rect: Rect,
    painter: &Painter,
    p: &Palette,
    title: Option<Rect>,
) -> Vec<Shape> {
    let ctx = painter.ctx();
    let ppp = ctx.pixels_per_point();
    let r = pixels::snap_rect(rect, ppp);
    let tex = cache::texture(ctx, LOOK, "twill", twill);
    let mut twill = cache::tile(painter, r, tex, Pos2::ZERO, Color32::WHITE);
    let round = visuals::form(LOOK).sheet_radius;
    match part {
        Part::Bar => {
            let mut shapes = vec![twill];
            shapes.extend(sewn(painter, "bar stitches", r, |r| {
                let y = r.bottom() - f32::from(BAR_ROOM) / 2.0 - THICK / 2.0;
                vec![across(r.left(), r.right(), y)]
            }));
            shapes
        }
        Part::Strip => {
            let mut shapes = vec![twill];
            shapes.extend(sewn(painter, "strip stitches", r, |r| {
                vec![across(r.left(), r.right(), r.top() + 3.0)]
            }));
            shapes
        }
        Part::List => vec![twill],
        Part::Main => {
            rounded(&mut twill, round);
            let mut shapes = vec![twill];
            let bend = f32::from(round);
            shapes.extend(sewn(painter, "view stitches", r, |r| edged(r, bend)));
            shapes.push(cache::sized(ctx, LOOK, "view rivets", rect, |size, ppp| {
                rivets(size, true, ppp)
            }));
            shapes
        }
        Part::Sheet => {
            rounded(&mut twill, round);
            let mut shapes = vec![twill];
            let bend = f32::from(round);
            shapes.extend(sewn(painter, "sheet stitches", r, |r| edged(r, bend)));
            if let (Some(t), Some(band)) = (title, p.band) {
                shapes.extend(patch(painter, t, band.fill));
            }
            shapes.push(cache::sized(
                ctx,
                LOOK,
                "sheet rivets",
                rect,
                |size, ppp| rivets(size, false, ppp),
            ));
            shapes
        }
    }
}

/// `shape`, a tiled rectangle, with its corners `radius` round, as the
/// part it covers has.
fn rounded(shape: &mut Shape, radius: u8) {
    if let Shape::Rect(r) = shape {
        r.corner_radius = CornerRadius::same(radius);
    }
}

/// Twill, a texel to a pixel: ribs running up to the right, each light
/// along one third and dark along another, a little stronger or weaker
/// along their length as threads are. A tile is `RIBS` ribs across, so
/// it wraps where the ribs do.
fn twill(ppp: f32) -> ColorImage {
    let rib = pixels::texels(RIB, ppp);
    let n = rib * RIBS;
    let mut image = ColorImage::filled([n, n], Color32::TRANSPARENT);
    let light = faded(THREAD, LIGHT);
    for y in 0..n {
        for x in 0..n {
            let k = ((x + y) / rib) % RIBS;
            let d = (x + y) % rib;
            let along = (x + n - y) % n / (2 * rib);
            let v = hash(seed(&[k as u64, along as u64, 51]));
            let third = rib as f32 / 3.0;
            image[(x, y)] = if (d as f32) < third {
                faded(light, 0.55 + 0.45 * v)
            } else if d as f32 >= rib as f32 - third {
                faded(Color32::BLACK, SHADOW * (0.6 + 0.4 * v))
            } else {
                Color32::TRANSPARENT
            };
        }
    }
    image
}

/// A plain leather patch behind a sheet's title at `t`, edged darker and
/// stitched round, reaching into the room kept under the title.
fn patch(painter: &Painter, t: Rect, leather: Color32) -> Vec<Shape> {
    let ppp = painter.pixels_per_point();
    let r = pixels::snap_rect(
        Rect::from_min_max(
            t.min - vec2(10.0, 6.0),
            pos2(t.right() + 14.0, t.bottom() + TITLE_ROOM),
        ),
        ppp,
    );
    let corner = CornerRadius::same(4);
    let edge = Stroke::new(pixels::px(ppp), LEATHER_EDGE);
    let mut shapes = vec![Shape::Rect(RectShape::new(
        r,
        corner,
        leather,
        edge,
        StrokeKind::Inside,
    ))];
    shapes.extend(sewn(painter, "patch stitches", r, |r| {
        let inset = 3.0;
        let (l, rt) = (r.left() + inset + 4.0, r.right() - inset - 4.0);
        let (top, bottom) = (r.top() + inset + 4.0, r.bottom() - inset - 4.0);
        vec![
            across(l, rt, r.top() + inset),
            across(l, rt, r.bottom() - inset - THICK),
            down(top, bottom, r.left() + inset),
            down(top, bottom, r.right() - inset - THICK),
        ]
    }));
    shapes
}

/// Copper rivets in the corners of a part of `size`: all four, or the top
/// two only, each with its shadow and a shine.
fn rivets(size: Vec2, all: bool, ppp: f32) -> Mesh {
    let mut at = vec![pos2(9.0, 9.0), pos2(size.x - 9.0, 9.0)];
    if all {
        at.extend([pos2(9.0, size.y - 9.0), pos2(size.x - 9.0, size.y - 9.0)]);
    }
    let mut shapes = Vec::new();
    for c in at {
        shapes.push(Shape::circle_filled(
            c + vec2(0.6, 0.9),
            5.3,
            faded(Color32::BLACK, 0.56),
        ));
        shapes.push(Shape::circle_filled(c, 4.8, LEATHER_EDGE));
        shapes.push(Shape::circle_filled(c, 4.0, COPPER));
        shapes.push(Shape::circle_filled(c - vec2(1.0, 1.2), 2.0, COPPER_LIGHT));
    }
    tessellated(shapes, ppp)
}

/// The shown project's row at `rect`, a patch stitched on: a row of
/// stitches along its top and its foot, inside it, clear of its text and
/// of its marker on the left.
pub fn shown_row(painter: &Painter, rect: Rect) -> Vec<Shape> {
    if rect.width() < 34.0 {
        return Vec::new();
    }
    sewn(painter, "row stitches", rect, |r| {
        let (from, to) = (r.left() + 8.0, r.right() - 6.0);
        vec![
            across(from, to, r.top() + 3.0),
            across(from, to, r.bottom() - 3.0 - THICK),
        ]
    })
}

/// Under a section heading whose text is at `rect`: a row of stitches,
/// in the gap under it.
pub fn heading(painter: &Painter, rect: Rect) -> Vec<Shape> {
    let thread = Rect::from_min_size(
        pos2(rect.left(), rect.bottom() + 1.5),
        vec2(rect.width() + 6.0, THICK),
    );
    sewn(painter, "heading stitches", thread, |r| {
        vec![across(r.left(), r.right(), r.top())]
    })
}

/// Twill, a row of stitches and a rivet on the theme's card.
pub fn card(painter: &Painter, rect: Rect) {
    let ctx = painter.ctx();
    let tex = cache::texture(ctx, LOOK, "twill", twill);
    let r = pixels::snap_rect(rect, ctx.pixels_per_point());
    let mut twill = cache::tile(painter, r, tex, Pos2::ZERO, Color32::WHITE);
    rounded(&mut twill, 8);
    painter.add(twill);
    let right = r.left() + r.width() * 0.58;
    painter.extend(sewn(painter, "card stitches", r, |r| {
        let right = r.left() + r.width() * 0.58;
        vec![
            across(right, r.right() - 6.0, r.top() + 6.0),
            down(r.top() + 12.0, r.bottom() - 22.0, r.right() - 8.0),
        ]
    }));
    painter.circle_filled(pos2(right + 8.0, r.top() + 16.0), 3.5, COPPER);
    painter.circle_filled(pos2(right + 7.2, r.top() + 15.2), 1.4, COPPER_LIGHT);
}

/// The strongest colours drawn behind text: the twill's light ribs over
/// each fill they lie on.
pub fn strongest(p: &Palette) -> Vec<(&'static str, Color32)> {
    let light = faded(THREAD, LIGHT);
    vec![
        ("twill on the surface", over(light, p.surface)),
        ("twill on the list", over(light, p.list)),
        ("twill on the bar", over(light, p.bar())),
        ("twill on the strip", over(light, p.strip)),
    ]
}
