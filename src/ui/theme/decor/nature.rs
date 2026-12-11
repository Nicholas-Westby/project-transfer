//! Nature: a light wood and fern world. Wood grain on the session bar, the
//! activity strip and the band behind a sheet's title; moss along the
//! bar's foot and the top of the strip; fern fronds rising from the foot
//! of the project list and of the project view, and one hanging into the
//! view's top right, where a low sun glows warm; a vine with two leaves
//! under section headings, and a leaf at the shown project's corner.
//!
//! The grain, the ferns and the sun lie under text, so each is faint by
//! rule (`strongest`), a fern over the sun too. Moss lies in room kept for
//! it, and the vine and the leaf beside what they mark, over no text.

use super::super::Palette;
use super::brush::{polyline, tessellated};
use super::{Part, cache, pixels};
use crate::ui::theme::contrast::over;
use crate::ui::theme::{Look, visuals};
use egui::epaint::Mesh;
use egui::{Color32, Context, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use growth::{frond, grain, moss};
use std::f32::consts::TAU;

#[path = "nature_growth.rs"]
mod growth;

/// The room the session bar keeps along its foot for moss.
pub const BAR_ROOM: i8 = 6;
const LOOK: Look = Look::Nature;
const FERN: Color32 = Color32::from_rgb(0x1D, 0x6F, 0x52);
const GRAIN: Color32 = Color32::from_rgb(0x7A, 0x5A, 0x30);
const SUN: Color32 = Color32::from_rgb(0xFF, 0xD9, 0x8A);
const MOSS: Color32 = Color32::from_rgb(0x7E, 0xA8, 0x59);
const MOSS_DEEP: Color32 = Color32::from_rgb(0x35, 0x73, 0x47);
const LEAF: Color32 = Color32::from_rgb(0x4A, 0x86, 0x3A);
/// How strong the ferns, the grain and the sun are at their strongest.
const FERNED: f32 = 0.10;
const GRAINED: f32 = 0.075;
const SUNNED: f32 = 0.44;
/// A tile of grain, a frond and moss, in points: a texel a point. Moss
/// fills the room kept for it, so all of it shows.
const GRAIN_TILE: [usize; 2] = [256, 64];
const FROND: [usize; 2] = [150, 230];
const MOSS_TILE: [usize; 2] = [128, BAR_ROOM as usize];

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
    let grain = |on: Rect| {
        let tex = cache::soft_texture(ctx, LOOK, "grain", grain);
        cache::tile_soft(painter, on, tex, r.min, Color32::WHITE)
    };
    // A frond is cut off where the part ends, at its edge, and round its
    // corner as the part is, so no leaf shows past it.
    let stamp = |name: &'static str, hanging: bool, at: Pos2, corner: CornerRadius| {
        let tex = cache::soft_texture(ctx, LOOK, name, || frond(hanging));
        let size = vec2(FROND[0] as f32, FROND[1] as f32);
        let place = Rect::from_min_size(at, size);
        let mut shape = cache::tile_soft(painter, place, tex, place.min, Color32::WHITE);
        if let Shape::Rect(s) = &mut shape {
            s.corner_radius = corner;
        }
        shape
    };
    let round = visuals::form(LOOK).sheet_radius;
    let room = f32::from(BAR_ROOM);
    match part {
        Part::Bar => {
            let tex = cache::soft_texture(ctx, LOOK, "moss", || moss(true));
            let foot = Rect::from_min_max(pos2(r.left(), r.bottom() - room), r.max);
            vec![
                grain(r),
                cache::tile_soft(painter, foot, tex, foot.min, Color32::WHITE),
            ]
        }
        Part::Strip => {
            let tex = cache::soft_texture(ctx, LOOK, "moss hanging", || moss(false));
            let top = Rect::from_min_max(r.min, pos2(r.right(), r.top() + room));
            vec![
                grain(r),
                cache::tile_soft(painter, top, tex, top.min, Color32::WHITE),
            ]
        }
        Part::List => {
            let at = pos2(r.left(), r.bottom() - FROND[1] as f32);
            vec![stamp("frond", false, at, CornerRadius::ZERO)]
        }
        Part::Main => {
            let foot = pos2(r.left(), r.bottom() - FROND[1] as f32);
            let top = pos2(r.right() - FROND[0] as f32, r.top());
            vec![
                sun(r),
                stamp(
                    "frond",
                    false,
                    foot,
                    CornerRadius {
                        sw: round,
                        ..CornerRadius::ZERO
                    },
                ),
                stamp(
                    "frond hanging",
                    true,
                    top,
                    CornerRadius {
                        ne: round,
                        ..CornerRadius::ZERO
                    },
                ),
            ]
        }
        Part::Sheet => match (title, p.band) {
            (Some(t), Some(band)) => {
                let form = visuals::form(LOOK);
                let corner = (f32::from(form.sheet_radius) - visuals::edge(&form, ppp)).max(0.0);
                let top = CornerRadius {
                    nw: corner as u8,
                    ne: corner as u8,
                    sw: 0,
                    se: 0,
                };
                let bottom = pixels::snap(t.bottom() + 4.0, ppp);
                let wood = Rect::from_min_max(r.min, pos2(r.right(), bottom));
                let mut grained = grain(wood);
                if let Shape::Rect(g) = &mut grained {
                    g.corner_radius = top;
                }
                vec![Shape::rect_filled(wood, top, band.fill), grained]
            }
            _ => Vec::new(),
        },
    }
}

/// A low sun glowing warm in the project view's top right, its light
/// fading out before the view's corner.
fn sun(r: Rect) -> Shape {
    let at = r.right_top() + vec2(-120.0, 80.0);
    let disc = Rect::from_center_size(at, Vec2::splat(70.0));
    super::brush::glow(disc, 35, faded(SUN, SUNNED), 140.0)
}

/// A leaf from `a` to `b`, `wide` across at its widest.
fn leaf(a: Pos2, b: Pos2, wide: f32, color: Color32) -> Shape {
    let along = b - a;
    let n = vec2(-along.y, along.x).normalized() * wide / 2.0;
    let points = (0..=8)
        .map(|i| {
            let t = i as f32 / 8.0;
            a + along * t + n * (std::f32::consts::PI * t).sin()
        })
        .chain((1..8).rev().map(|i| {
            let t = i as f32 / 8.0;
            a + along * t - n * (std::f32::consts::PI * t).sin()
        }))
        .collect();
    Shape::convex_polygon(points, color, Stroke::NONE)
}

/// Under a section heading whose text is at `rect`: a vine waving along
/// the gap under it, with two leaves at its end.
pub fn heading(ctx: &Context, rect: Rect) -> Vec<Shape> {
    let under = Rect::from_min_size(
        pos2(rect.left(), rect.bottom() + 0.5),
        vec2(rect.width() + 18.0, 6.0),
    );
    vec![cache::sized(ctx, LOOK, "vine", under, |size, ppp| {
        let n = (size.x / 4.0).ceil().max(2.0) as usize;
        // Rising a little as it goes, so no stretch of it lies level, which
        // would have to lie on the pixels.
        let points: Vec<Pos2> = (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                let x = (size.x - 10.0) * t;
                pos2(x, 2.8 + 0.9 * (x / 16.0 * TAU).sin() - 0.6 * t)
            })
            .collect();
        let mut mesh = Mesh::default();
        polyline(
            &mut mesh,
            &points,
            pixels::whole(1.2, ppp),
            faded(LEAF, 0.9),
            ppp,
        );
        let end = points[n];
        let leaves = [
            leaf(end, end + vec2(9.0, -3.0), 4.0, LEAF),
            leaf(end - vec2(5.0, 0.0), end + vec2(1.0, 3.0), 3.4, LEAF),
        ];
        mesh.append(tessellated(leaves, ppp));
        mesh
    })]
}

/// At the shown project's row at `rect`: a leaf on its top right corner,
/// in the room above it, clear of its text.
pub fn shown_row(ctx: &Context, rect: Rect) -> Vec<Shape> {
    // From its stalk at the foot left to its tip at the top right.
    let place = Rect::from_min_max(
        pos2(rect.right() - 16.0, rect.top() - 2.5),
        pos2(rect.right() - 4.0, rect.top() + 3.0),
    );
    vec![cache::sized(ctx, LOOK, "row leaf", place, |size, ppp| {
        let (a, b) = (pos2(0.0, size.y), pos2(size.x, 0.0));
        tessellated([leaf(a, b, 5.0, LEAF)], ppp)
    })]
}

/// A plank of wood with moss, a frond and the sun on the theme's card.
pub fn card(painter: &Painter, rect: Rect, p: &Palette) {
    let ppp = painter.pixels_per_point();
    let plank = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 7.0));
    let top = CornerRadius {
        nw: 8,
        ne: 8,
        sw: 0,
        se: 0,
    };
    painter.rect_filled(plank, top, p.bar());
    painter.line_segment(
        [plank.left_bottom(), plank.right_bottom()],
        Stroke::new(pixels::whole(1.5, ppp), MOSS),
    );
    let sun = pos2(rect.right() - 16.0, rect.top() + 18.0);
    painter.circle_filled(sun, 7.0, faded(SUN, 0.8));
    let foot = pos2(rect.right() - 30.0, rect.bottom() - 4.0);
    let stem = Stroke::new(pixels::whole(1.2, ppp), faded(FERN, 0.7));
    let tip = foot + vec2(14.0, -34.0);
    painter.line_segment([foot, tip], stem);
    for i in 1..6 {
        let at = foot + (tip - foot) * (i as f32 / 6.0);
        let long = 9.0 - i as f32;
        painter.line_segment([at, at + vec2(-long, -2.0)], stem);
        painter.line_segment([at, at + vec2(long * 0.8, 1.5)], stem);
    }
}

/// The strongest colours drawn behind text and controls: the grain on
/// each wooden fill, a frond on the list and the view, and the sun on the
/// view, with a frond over it where they meet, as they are drawn.
pub fn strongest(p: &Palette) -> Vec<(&'static str, Color32)> {
    let (fern, grain, sun) = (
        faded(FERN, FERNED),
        faded(GRAIN, GRAINED),
        faded(SUN, SUNNED),
    );
    let mut out = vec![
        ("the grain on the bar", over(grain, p.bar())),
        ("the grain on the strip", over(grain, p.strip)),
        ("a frond on the list", over(fern, p.list)),
        ("a frond on the surface", over(fern, p.surface)),
        ("the sun on the surface", over(sun, p.surface)),
        ("a frond over the sun", over(fern, over(sun, p.surface))),
    ];
    if let Some(band) = p.band {
        out.push(("the grain on a title band", over(grain, band.fill)));
    }
    out
}
