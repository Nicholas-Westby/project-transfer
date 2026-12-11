//! Denim's stitching: rows of gold dashes in whole pixels, all the rows
//! of a part one mesh on the tile of a single stitch.

use super::super::brush::corners;
use super::super::{cache, pixels};
use super::{DASH, GAP, GOLD, LOOK, ROWS, THICK};
use egui::epaint::{Mesh, Vertex};
use egui::{Color32, ColorImage, Painter, Pos2, Rect, Shape, TextureId, pos2};

/// A row of stitches: where its thread starts, at its top left, where it
/// ends along its length, and whether it runs across or down.
#[derive(Clone, Copy)]
pub(super) struct Row {
    at: Pos2,
    to: f32,
    across: bool,
}

/// A row across from `from` to `to`, its thread's top at `y`.
pub(super) fn across(from: f32, to: f32, y: f32) -> Row {
    Row {
        at: pos2(from, y),
        to,
        across: true,
    }
}

/// A row down from `from` to `to`, its thread's left at `x`.
pub(super) fn down(from: f32, to: f32, x: f32) -> Row {
    Row {
        at: pos2(x, from),
        to,
        across: false,
    }
}

/// A tile of one stitch, a dash and its gap, the thread running across
/// with a clear texel above and below it.
pub(super) fn stitch(ppp: f32) -> ColorImage {
    let period = pixels::texels(DASH + GAP, ppp);
    let dash = ((DASH / (DASH + GAP)) * period as f32).round() as usize;
    let thick = pixels::texels(THICK, ppp);
    let mut image = ColorImage::filled([period, thick + 2], Color32::TRANSPARENT);
    for i in 0..dash.clamp(1, period - 1) {
        for t in 1..=thick {
            // The twisted thread catches light on one edge.
            let light = (thick - t) as f32 / thick as f32;
            image[(i, t)] = crate::ui::theme::mix(GOLD, Color32::WHITE, 0.56 * light);
        }
    }
    image
}

/// The rows `rows` gives for `area` as one mesh on a stitch's tile, a quad
/// a row, a texel to a pixel, each row's dashes starting where it does; a
/// row down takes the tile turned. Made once for `area`'s size and the
/// density, from the rows `rows` gives for that size at the origin, and
/// moved onto `area` (`cache::sized`): `name` says which rows they are.
pub(super) fn sewn(
    painter: &Painter,
    name: &'static str,
    area: Rect,
    rows: impl FnOnce(Rect) -> Vec<Row>,
) -> Vec<Shape> {
    let ctx = painter.ctx();
    let (tex, [period, high]) = cache::texture(ctx, LOOK, "stitch", stitch);
    let shape = cache::sized(ctx, LOOK, name, area, |size, ppp| {
        let rows = rows(Rect::from_min_size(Pos2::ZERO, size));
        mesh(tex, [period, high], &rows, ppp)
    });
    match &shape {
        Shape::Mesh(m) if m.is_empty() => Vec::new(),
        _ => vec![shape],
    }
}

fn mesh(tex: TextureId, [period, high]: [usize; 2], rows: &[Row], ppp: f32) -> Mesh {
    let (px, wide) = (pixels::px(ppp), high as f32 / ppp);
    let mut mesh = Mesh::with_texture(tex);
    for row in rows {
        let (x, y) = (pixels::snap(row.at.x, ppp), pixels::snap(row.at.y, ppp));
        let end = pixels::snap(row.to, ppp);
        let long = end - if row.across { x } else { y };
        if long <= 0.0 {
            continue;
        }
        let u = long * ppp / period as f32;
        let (place, uv) = if row.across {
            let place = Rect::from_min_max(pos2(x, y - px), pos2(end, y - px + wide));
            (
                place,
                [pos2(0.0, 0.0), pos2(u, 0.0), pos2(u, 1.0), pos2(0.0, 1.0)],
            )
        } else {
            let place = Rect::from_min_max(pos2(x - px, y), pos2(x - px + wide, end));
            (
                place,
                [pos2(0.0, 0.0), pos2(0.0, 1.0), pos2(u, 1.0), pos2(u, 0.0)],
            )
        };
        let i = mesh.vertices.len() as u32;
        for (pos, uv) in corners(place).into_iter().zip(uv) {
            mesh.vertices.push(Vertex {
                pos,
                uv,
                color: Color32::WHITE,
            });
        }
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    }
    mesh
}

/// Two rows of stitches just inside each edge of `r`, stopping short of
/// its corners, `bend` round.
pub(super) fn edged(r: Rect, bend: f32) -> Vec<Row> {
    let clear = bend + 4.0;
    if r.width() < 3.0 * clear || r.height() < 3.0 * clear {
        return Vec::new();
    }
    let (l, rt) = (r.left() + clear, r.right() - clear);
    let (t, b) = (r.top() + clear, r.bottom() - clear);
    ROWS.into_iter()
        .flat_map(|inset| {
            [
                across(l, rt, r.top() + inset),
                across(l, rt, r.bottom() - inset - THICK),
                down(t, b, r.left() + inset),
                down(t, b, r.right() - inset - THICK),
            ]
        })
        .collect()
}
