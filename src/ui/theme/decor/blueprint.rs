//! Blueprint: a drawing on blue paper. A fine pale grid over every part,
//! heavier every fifth line; crop marks at the corners of sheets and of
//! the project view; a ruler with ticks along the foot of the session
//! bar; dashed construction lines round the shown project and round
//! sheets. Nothing glows.
//!
//! The grid lies under text, so it is pale by rule (`strongest`); crop
//! marks, the ruler and the dashed lines lie in margins and rooms kept for
//! them, or round what they mark, never across its text.

use super::super::Palette;
use super::brush::quad;
use super::{Part, cache, pixels};
use crate::ui::theme::Look;
use crate::ui::theme::contrast::over;
use egui::epaint::Mesh;
use egui::{Color32, ColorImage, Painter, Pos2, Rect, Shape, pos2, vec2};

const LINE: Color32 = Color32::from_rgb(0xC8, 0xE0, 0xFF);
/// A grid line's strength, and every fifth one's.
const FINE: f32 = 0.065;
const MAJOR: f32 = 0.16;
/// How strong the grid is on the surface, for its lighter blue.
const ON_SURFACE: f32 = 0.7;
/// A grid cell, in points.
const CELL: f32 = 16.0;
/// The room the session bar keeps for its ruler, in points.
pub const BAR_ROOM: i8 = 9;

fn faded(c: Color32, t: f32) -> Color32 {
    c.gamma_multiply(t)
}

/// What the look draws for `part`, filling `rect`.
pub fn part(part: Part, rect: Rect, painter: &Painter) -> Vec<Shape> {
    let ctx = painter.ctx();
    // The project view and sheets are a lighter blue, so the grid is
    // fainter there for text to keep its contrast.
    let grid = |strength: f32| {
        let tex = cache::texture(ctx, Look::Blueprint, "grid", grid);
        let tint = Color32::WHITE.gamma_multiply(strength);
        cache::tile(painter, rect, tex, Pos2::ZERO, tint)
    };
    let marks = |name| cache::placed(ctx, Look::Blueprint, name, rect, crops);
    match part {
        Part::Bar => vec![cache::placed(ctx, Look::Blueprint, "ruler", rect, ruler)],
        Part::List | Part::Strip => vec![grid(1.0)],
        Part::Main => vec![grid(ON_SURFACE), marks("main marks")],
        Part::Sheet => vec![
            grid(ON_SURFACE),
            marks("sheet marks"),
            cache::placed(ctx, Look::Blueprint, "sheet dashes", rect, |r, ppp| {
                dashes(r.shrink(7.0), ppp)
            }),
        ],
    }
}

/// Five cells each way, a line along the top and the left of each, the
/// first of the five heavier, in whole pixels.
fn grid(ppp: f32) -> ColorImage {
    let cell = pixels::texels(CELL, ppp);
    let n = cell * 5;
    let mut image = ColorImage::filled([n, n], Color32::TRANSPARENT);
    for i in 0..n {
        for j in (0..n).step_by(cell) {
            let c = faded(LINE, if j == 0 { MAJOR } else { FINE });
            image[(i, j)] = c;
            image[(j, i)] = c;
        }
    }
    image
}

/// Ticks along the foot of the session bar, in its room: short ones every
/// cell, longer ones every fifth.
fn ruler(rect: Rect, ppp: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let hair = pixels::px(ppp);
    let foot = pixels::snap(rect.bottom() - 1.0, ppp);
    let base = [
        pos2(rect.left(), foot),
        pos2(rect.right(), foot),
        pos2(rect.right(), foot + hair),
        pos2(rect.left(), foot + hair),
    ];
    quad(&mut mesh, base, [faded(LINE, 0.7); 4]);
    let step = pixels::whole(CELL / 2.0, ppp);
    let mut x = pixels::snap(rect.left(), ppp);
    let mut i = 0;
    while x < rect.right() {
        let tall = match i % 10 {
            0 => f32::from(BAR_ROOM) - 2.0,
            5 => 4.0,
            _ => 2.5,
        };
        let t = pixels::snap(foot - tall, ppp);
        let tick = [
            pos2(x, t),
            pos2(x + hair, t),
            pos2(x + hair, foot),
            pos2(x, foot),
        ];
        quad(&mut mesh, tick, [faded(LINE, 0.7); 4]);
        x += step;
        i += 1;
    }
    mesh
}

/// An L at each corner of `rect`, 4 points inside it, its arms stopping 3
/// points short of the corner, as a printer's crop marks stand off theirs.
fn crops(rect: Rect, ppp: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let hair = pixels::whole(1.0, ppp);
    let (gap, long) = (pixels::whole(3.0, ppp), pixels::whole(12.0, ppp));
    let r = pixels::snap_rect(rect.shrink(4.0), ppp);
    let c = faded(LINE, 0.96);
    for (corner, sx, sy) in [
        (r.left_top(), 1.0, 1.0),
        (r.right_top(), -1.0, 1.0),
        (r.right_bottom(), -1.0, -1.0),
        (r.left_bottom(), 1.0, -1.0),
    ] {
        let across = Rect::from_two_pos(
            corner + vec2(sx * gap, 0.0),
            corner + vec2(sx * (gap + long), sy * hair),
        );
        let down = Rect::from_two_pos(
            corner + vec2(0.0, sy * gap),
            corner + vec2(sx * hair, sy * (gap + long)),
        );
        for bar in [across, down] {
            quad(&mut mesh, super::brush::corners(bar), [c; 4]);
        }
    }
    mesh
}

/// A dashed line round `rect`, a pixel wide.
pub fn dashes(rect: Rect, ppp: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let hair = pixels::px(ppp);
    let r = pixels::snap_rect(rect, ppp);
    let (dash, gap) = (pixels::whole(6.0, ppp), pixels::whole(4.0, ppp));
    let c = faded(LINE, 0.75);
    let mut run = |from: Pos2, along: egui::Vec2, length: f32, thick: egui::Vec2| {
        let mut t = 0.0;
        while t < length {
            let end = (t + dash).min(length);
            let a = from + along * t;
            let b = from + along * end + thick;
            quad(
                &mut mesh,
                super::brush::corners(Rect::from_two_pos(a, b)),
                [c; 4],
            );
            t += dash + gap;
        }
    };
    run(r.left_top(), vec2(1.0, 0.0), r.width(), vec2(0.0, hair));
    run(
        r.left_bottom() - vec2(0.0, hair),
        vec2(1.0, 0.0),
        r.width(),
        vec2(0.0, hair),
    );
    run(r.left_top(), vec2(0.0, 1.0), r.height(), vec2(hair, 0.0));
    run(
        r.right_top() - vec2(hair, 0.0),
        vec2(0.0, 1.0),
        r.height(),
        vec2(hair, 0.0),
    );
    mesh
}

/// Round the shown project's row at `rect`: a dashed line just outside.
pub fn shown_row(ctx: &egui::Context, rect: Rect) -> Vec<Shape> {
    let around = rect.expand(2.0);
    vec![cache::sized(
        ctx,
        Look::Blueprint,
        "shown row",
        around,
        |size, ppp| dashes(Rect::from_min_size(Pos2::ZERO, size), ppp),
    )]
}

/// A hint of the grid and a crop mark on the theme's card.
pub fn card(painter: &Painter, rect: Rect) {
    let hair = pixels::whole(1.0, painter.pixels_per_point());
    let fine = egui::Stroke::new(hair, faded(LINE, 0.25));
    let mut x = rect.left() + 8.0;
    while x < rect.right() {
        painter.line_segment(
            [pos2(x, rect.top() + 1.0), pos2(x, rect.bottom() - 1.0)],
            fine,
        );
        x += 8.0;
    }
    let mut y = rect.top() + 8.0;
    while y < rect.bottom() {
        painter.line_segment(
            [pos2(rect.left() + 1.0, y), pos2(rect.right() - 1.0, y)],
            fine,
        );
        y += 8.0;
    }
}

/// The strongest colour drawn behind text: a heavier grid line.
pub fn strongest(p: &Palette) -> Vec<(&'static str, Color32)> {
    // Where lines cross, a texel holds one of them, not both.
    let line = |strength: f32| faded(LINE, MAJOR * strength);
    vec![
        ("the grid on the ground", over(line(1.0), p.ground)),
        ("the grid on the list", over(line(1.0), p.list)),
        ("the grid on the strip", over(line(1.0), p.strip)),
        ("the grid on the surface", over(line(ON_SURFACE), p.surface)),
    ]
}
