//! A striped sunset behind two ridges at the vanishing point of the
//! list's grid. Only draw it when the sky is clear of the list's controls.

use super::super::brush::{corners, hash, line, quad, tessellated};
use super::super::{cache, pixels};
use super::{CYAN, FLOOR, MAGENTA};
use crate::ui::theme::{Look, hex, mix};
use egui::epaint::Mesh;
use egui::{Color32, Context, Rect, Shape, Stroke, pos2, vec2};

pub(super) fn sky(ctx: &Context, list: Rect, end: f32) -> Option<Shape> {
    let horizon = list.bottom() - list.height() * FLOOR;
    let height = (horizon - end - 14.0).min(134.0);
    if height < 54.0 {
        return None;
    }
    let room = Rect::from_min_max(
        pos2(list.left(), horizon - height),
        pos2(list.right(), horizon),
    );
    Some(cache::placed(ctx, Look::FutureNeon, "sunset", room, sunset))
}

fn sunset(r: Rect, ppp: f32) -> Mesh {
    let r = pixels::snap_rect(r, ppp);
    let mut mesh = Mesh::default();
    let haze = MAGENTA.gamma_multiply(0.24);
    let clear = Color32::TRANSPARENT;
    quad(&mut mesh, corners(r), [clear, clear, haze, haze]);
    let radius = (r.height() * 0.44).min(r.width() * 0.23);
    let centre = r.center_bottom() - vec2(0.0, radius * 1.05);
    // Clip each band to the disc with chords. The top is a single
    // unbroken cap, the horizontal gaps widening nearer the horizon.
    let mut shapes = Vec::new();
    for (top, bottom) in [
        (-1.0, -0.3),
        (-0.25, -0.08),
        (-0.01, 0.14),
        (0.23, 0.36),
        (0.46, 0.56),
        (0.68, 0.76),
        (0.87, 0.93),
    ] {
        let steps = if top == -1.0 { 16 } else { 3 };
        let arc = |i: usize, side: f32| {
            let t = i as f32 / steps as f32;
            // Sample closer together at the pole to keep the cap round.
            let y = top + (bottom - top) * if top == -1.0 { t * t } else { t };
            centre + vec2(side * (1.0 - y * y).max(0.0).sqrt(), y) * radius
        };
        let right = (0..=steps).map(|i| arc(i, 1.0));
        let left = (usize::from(top == -1.0)..=steps)
            .rev()
            .map(|i| arc(i, -1.0));
        let points = right.chain(left).collect();
        shapes.push(Shape::convex_polygon(points, Color32::WHITE, Stroke::NONE));
    }
    let mut sun = tessellated(shapes, ppp);
    for v in &mut sun.vertices {
        let t = (0.5 + 0.5 * (v.pos.y - centre.y) / radius).clamp(0.0, 1.0);
        let color = mix(hex(0xFFBD71), MAGENTA, t);
        v.color = color.gamma_multiply(0.9 * f32::from(v.color.a()) / 255.0);
    }
    mesh.append(sun);
    for (layer, ink, light) in [(0, 0x361952, MAGENTA), (1, 0x140F34, CYAN)] {
        let peak = |i: u64| {
            let x = i as f32 / 12.0;
            let tall = 0.06 + hash(i + 17 * layer) * 0.41;
            let hill = tall * (0.4 + (x - 0.5).abs()) * (1.0 - 0.4 * layer as f32);
            pos2(r.left() + x * r.width(), r.bottom() - hill * r.height())
        };
        let floor = |x| pos2(x, r.bottom());
        let lit = light.gamma_multiply(0.44);
        for i in 0..12 {
            let (a, b) = (peak(i), peak(i + 1));
            quad(&mut mesh, [a, b, floor(b.x), floor(a.x)], [hex(ink); 4]);
            line(&mut mesh, (a, b), pixels::px(ppp), (lit, lit), ppp);
        }
    }
    let foot = Rect::from_min_size(r.left_bottom(), vec2(r.width(), 34.0));
    let violet = hex(0x8241FF).gamma_multiply(0.15);
    quad(&mut mesh, corners(foot), [violet, violet, clear, clear]);
    mesh
}
