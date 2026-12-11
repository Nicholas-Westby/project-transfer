//! Whiteboard's metal and fittings: the rails of the session bar and the
//! activity strip, the board's light and the ghosts of old writing on it,
//! its frame with plastic on the corners, the tray along its foot and a
//! magnet that holds a sheet up.

use super::super::super::Palette;
use super::super::brush::{corners, hash, quad, seed, tessellated};
use super::super::pixels;
use super::{ALU, ALU_DARK, ALU_LIGHT, BAR_ROOM, CAP, FRAME, GHOST, SHADE, TILE, faded};
use egui::epaint::{Mesh, RectShape};
use egui::{Color32, ColorImage, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

/// A light line along the bar's top and a lip in its room at its foot,
/// shadowed underneath.
pub(super) fn bar_rail(rect: Rect, ppp: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let r = pixels::snap_rect(rect, ppp);
    let hair = pixels::px(ppp);
    let top = Rect::from_min_max(r.min, pos2(r.right(), r.top() + hair));
    quad(&mut mesh, corners(top), [faded(Color32::WHITE, 0.8); 4]);
    let lip = pixels::snap(r.bottom() - f32::from(BAR_ROOM), ppp);
    let face = Rect::from_min_max(pos2(r.left(), lip), pos2(r.right(), r.bottom() - hair));
    quad(&mut mesh, corners(face), [ALU_LIGHT, ALU_LIGHT, ALU, ALU]);
    let foot = Rect::from_min_max(pos2(r.left(), r.bottom() - hair), r.max);
    quad(&mut mesh, corners(foot), [ALU_DARK; 4]);
    mesh
}

/// The tray's rail: a shadow along the strip's top, in its margin, where
/// the rail meets the wall above it.
pub(super) fn strip_rail(rect: Rect, ppp: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let r = pixels::snap_rect(rect, ppp);
    let hair = pixels::px(ppp);
    let line = Rect::from_min_max(r.min, pos2(r.right(), r.top() + hair));
    quad(&mut mesh, corners(line), [ALU_DARK; 4]);
    let lip = Rect::from_min_max(
        pos2(r.left(), r.top() + hair),
        pos2(r.right(), pixels::snap(r.top() + 4.0, ppp)),
    );
    quad(
        &mut mesh,
        corners(lip),
        [ALU, ALU, Color32::TRANSPARENT, Color32::TRANSPARENT],
    );
    mesh
}

/// The board's light: brightest at its top left, greyest at its foot on
/// the right, with a band of sheen across, leaning right. Inside the
/// frame, whose inner corners cover the shading's.
pub(super) fn gloss(rect: Rect, ppp: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let r = pixels::snap_rect(rect, ppp).shrink(pixels::whole(FRAME, ppp));
    let mid = super::super::super::mix(Color32::WHITE, SHADE, 0.5);
    quad(&mut mesh, corners(r), [Color32::WHITE, mid, SHADE, mid]);
    // A band leaning right as it rises, its feet on the board's foot and
    // its top on the board's top, so it never leaves the board.
    let lean = r.height() * 0.45;
    let (wide, soft) = (22.0, 30.0);
    let foot = r.left() + r.width() * 0.3;
    if foot + lean + wide / 2.0 + soft > r.right() - 8.0 {
        return mesh;
    }
    let shine = faded(Color32::WHITE, 0.85);
    let clear = Color32::TRANSPARENT;
    let at = |dx: f32| [pos2(foot + lean + dx, r.top()), pos2(foot + dx, r.bottom())];
    let edges = [
        -wide / 2.0 - soft,
        -wide / 2.0,
        wide / 2.0,
        wide / 2.0 + soft,
    ];
    let colours = [clear, shine, shine, clear];
    for k in 0..3 {
        let ([a, b], [c, d]) = (at(edges[k]), at(edges[k + 1]));
        quad(
            &mut mesh,
            [a, c, d, b],
            [colours[k], colours[k + 1], colours[k + 1], colours[k]],
        );
    }
    mesh
}

/// The ghosts of writing wiped off: faint lines of old words and the
/// broad marks of the cloth, by a fixed hash, wrapping round the tile's
/// edges. A texel a point, smoothed: soft, it need not meet the pixels.
pub(super) fn ghosts(ink: Color32) -> ColorImage {
    let n = TILE;
    let size = n as f32;
    let mut alpha = vec![0.0_f32; n * n];
    let mut dab = |x: f32, y: f32, reach: f32, peak: f32| {
        let r = reach.ceil() as i64 + 1;
        for dy in -r..=r {
            for dx in -r..=r {
                let (px, py) = (x.floor() as i64 + dx, y.floor() as i64 + dy);
                let d = ((px as f32 + 0.5 - x).powi(2) + (py as f32 + 0.5 - y).powi(2)).sqrt();
                let a = peak * (1.0 - d / reach).clamp(0.0, 1.0);
                let at = py.rem_euclid(n as i64) as usize * n + px.rem_euclid(n as i64) as usize;
                alpha[at] = alpha[at].max(a);
            }
        }
    };
    // Lines of old words: a wavering run with loops, as handwriting has.
    for i in 0..7u64 {
        let h = |k: u64| hash(seed(&[i, k, 21]));
        let (x0, y0) = (h(1) * size, h(2) * size);
        let long = 50.0 + h(3) * 80.0;
        let peak = GHOST * (0.55 + 0.45 * h(4));
        let steps = (long * 2.0) as usize;
        for s in 0..steps {
            let t = s as f32 / 2.0;
            let wave = (t * 0.55 + h(5) * 6.0).sin() * 3.0 + (t * 0.13).sin() * 2.0;
            dab(x0 + t, y0 + wave, 1.3, peak);
        }
    }
    // The cloth's marks: broad, soft, curving.
    for i in 0..3u64 {
        let h = |k: u64| hash(seed(&[i, k, 22]));
        let (x0, y0) = (h(1) * size, h(2) * size);
        let bend = (h(3) - 0.5) * 0.02;
        for s in 0..120 {
            let t = s as f32;
            dab(x0 + t, y0 + bend * t * t, 7.0, GHOST * 0.45);
        }
    }
    let mut image = ColorImage::filled([n, n], Color32::TRANSPARENT);
    for (i, a) in alpha.into_iter().enumerate() {
        image[(i % n, i / n)] = faded(ink, a.min(GHOST));
    }
    image
}

/// An aluminium frame `wide` points across just inside `rect`, its outer
/// corners `radius` round, with grey plastic on its corners: a shadowed
/// outer edge and a light inner one. The plastic covers the corners, so
/// the metal runs straight between the pieces, a few quads and no curves.
pub(super) fn frame(rect: Rect, wide: f32, radius: u8, ppp: f32) -> Mesh {
    let r = pixels::snap_rect(rect, ppp);
    let w = pixels::whole(wide, ppp);
    let hair = pixels::px(ppp);
    // egui rounds a corner by half the piece's side at most: a piece at a
    // round corner is twice as large as the corner is round.
    let cap = pixels::whole((wide * 2.5).max(2.0 * f32::from(radius) + 2.0), ppp);
    let mut mesh = Mesh::default();
    let mut fill = |a: Pos2, b: Pos2, c: Color32| {
        let q = Rect::from_two_pos(a, b);
        if q.width() > 0.0 && q.height() > 0.0 {
            quad(&mut mesh, corners(q), [c; 4]);
        }
    };
    let (x0, x1) = (r.left() + cap, r.right() - cap);
    let (y0, y1) = (r.top() + cap, r.bottom() - cap);
    for (edge, inward) in [(r.top(), 1.0), (r.bottom(), -1.0)] {
        let inner = edge + inward * w;
        fill(pos2(x0, edge), pos2(x1, inner), ALU);
        fill(pos2(x0, edge), pos2(x1, edge + inward * hair), ALU_DARK);
        fill(pos2(x0, inner), pos2(x1, inner - inward * hair), ALU_LIGHT);
    }
    for (edge, inward) in [(r.left(), 1.0), (r.right(), -1.0)] {
        let inner = edge + inward * w;
        fill(pos2(edge, y0), pos2(inner, y1), ALU);
        fill(pos2(edge, y0), pos2(edge + inward * hair, y1), ALU_DARK);
        fill(pos2(inner, y0), pos2(inner - inward * hair, y1), ALU_LIGHT);
    }
    let mut pieces = Vec::new();
    for (i, corner) in corners(r).into_iter().enumerate() {
        let (sx, sy) = ([1.0, -1.0, -1.0, 1.0][i], [1.0, 1.0, -1.0, -1.0][i]);
        let far = corner + vec2(sx * cap, sy * cap);
        let piece = Rect::from_two_pos(corner, far);
        let mut c = CornerRadius::same(2);
        let outer = radius.max(2);
        match i {
            0 => c.nw = outer,
            1 => c.ne = outer,
            2 => c.se = outer,
            _ => c.sw = outer,
        }
        pieces.push(Shape::Rect(RectShape::filled(piece, c, CAP)));
    }
    mesh.append(tessellated(pieces, ppp));
    mesh
}

/// The tray along the board's foot, inside its frame: a ledge with a
/// shadow along its top, and on it two markers and an eraser, all in the
/// project view's margin under its content.
pub(super) fn tray(rect: Rect, p: &Palette, ppp: f32) -> Mesh {
    let r = pixels::snap_rect(rect, ppp);
    let foot = r.bottom() - pixels::whole(FRAME, ppp);
    let top = pixels::snap(foot - 5.0, ppp);
    let (from, to) = (r.left() + 34.0, r.right() - 34.0);
    if to - from < 212.0 {
        return Mesh::default();
    }
    let mut mesh = Mesh::default();
    let ledge = Rect::from_min_max(pos2(from, top), pos2(to, foot));
    quad(&mut mesh, corners(ledge), [ALU_LIGHT, ALU_LIGHT, ALU, ALU]);
    let hair = pixels::px(ppp);
    let line = Rect::from_min_max(pos2(from, top), pos2(to, top + hair));
    quad(&mut mesh, corners(line), [ALU_DARK; 4]);
    let body = Color32::from_rgb(0xF4, 0xF5, 0xF7);
    let lying = |x: f32, long: f32, color: Color32| {
        let at = Rect::from_min_size(pos2(x, top - 5.0), vec2(long, 5.0));
        let cap = Rect::from_min_size(pos2(x + long - 9.0, top - 5.5), vec2(9.0, 5.5));
        let band = Rect::from_min_size(pos2(x + 6.0, top - 5.0), vec2(8.0, 5.0));
        [
            Shape::rect_filled(at, CornerRadius::same(2), body),
            Shape::rect_stroke(
                at,
                CornerRadius::same(2),
                Stroke::new(hair, ALU_DARK),
                StrokeKind::Inside,
            ),
            Shape::rect_filled(band, CornerRadius::ZERO, color),
            Shape::rect_filled(cap, CornerRadius::same(2), color),
        ]
    };
    let mut shapes = Vec::new();
    shapes.extend(lying(to - 139.0, 38.0, p.route));
    shapes.extend(lying(to - 94.0, 34.0, p.removed));
    shapes.extend(lying(to - 53.0, 38.0, p.added));
    let felt = Rect::from_min_size(pos2(from + 30.0, top - 2.5), vec2(26.0, 2.5));
    let grip = Rect::from_min_size(pos2(from + 31.0, top - 7.0), vec2(24.0, 4.5));
    shapes.push(Shape::rect_filled(grip, CornerRadius::same(2), CAP));
    shapes.push(Shape::rect_filled(
        felt,
        CornerRadius::ZERO,
        Color32::from_rgb(0x4A, 0x4F, 0x57),
    ));
    mesh.append(tessellated(shapes, ppp));
    mesh
}

/// A magnet's box, in points; its middle is a point above the box's.
pub(super) const MAGNET: f32 = 20.0;

/// One round magnet in `color` in a tile `side` points across, a texel to
/// a pixel: its shadow, its body with a darker rim, and a shine, each edge
/// smoothed by how much of a texel it covers. One texture, not a few
/// hundred triangles, as each sheet shows two.
pub(super) fn magnet(ppp: f32, side: f32, color: Color32) -> ColorImage {
    let n = pixels::texels(side, ppp);
    let per = n as f32 / side;
    // Drawn for a tile `MAGNET` across, scaled to this one.
    let s = side / MAGNET;
    let mid = pos2(MAGNET / 2.0, MAGNET / 2.0 - 1.0) * s;
    // Each layer: its middle, its outer and inner radius, its colour.
    let layers = [
        (
            mid + vec2(0.8, 1.5) * s,
            7.0 * s,
            0.0,
            faded(Color32::BLACK, 0.18),
        ),
        (mid, 7.0 * s, 0.0, color),
        (mid, 7.0 * s, 6.0 * s, faded(Color32::BLACK, 0.25)),
        (
            mid - vec2(2.2, 2.2) * s,
            2.2 * s,
            0.0,
            faded(Color32::WHITE, 0.6),
        ),
    ];
    let samples = 4;
    let mut image = ColorImage::filled([n, n], Color32::TRANSPARENT);
    for y in 0..n {
        for x in 0..n {
            let mut out = [0.0_f32; 4];
            for (at, outer, inner, c) in layers {
                let mut inside = 0;
                for sy in 0..samples {
                    for sx in 0..samples {
                        let p = pos2(
                            (x as f32 + (sx as f32 + 0.5) / samples as f32) / per,
                            (y as f32 + (sy as f32 + 0.5) / samples as f32) / per,
                        );
                        let d = p.distance(at);
                        inside += usize::from(d <= outer && d >= inner);
                    }
                }
                let cover = inside as f32 / (samples * samples) as f32;
                let c = c.to_array().map(|v| f32::from(v) / 255.0);
                let keep = 1.0 - c[3] * cover;
                out = std::array::from_fn(|k| c[k] * cover + out[k] * keep);
            }
            let [r, g, b, a] = out.map(|v| (v * 255.0).round() as u8);
            image[(x, y)] = Color32::from_rgba_premultiplied(r, g, b, a);
        }
    }
    image
}
