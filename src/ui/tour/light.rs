//! What the guide's lamp shines on: the window dims but for the control the
//! tour points at.

use super::guide::{GOLD, INK, Pose};
use super::stage::Stage;
use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind, pos2};

/// How far round a control the light goes, and how wide its ring is.
const ROUND: f32 = 5.0;
const RING: f32 = 5.0;

/// Dims the window but for `lit`, the control the tour points at, and
/// rings that. The player still takes the clicks meant for it.
pub(super) fn shine(p: &Painter, stage: Stage, lit: Option<Rect>, pose: Option<&Pose>) {
    let dim = Color32::from_black_alpha(158);
    let screen = stage.view.union(stage.strip);
    let near = stage.view.shrink(RING);
    let lit = lit.map(|r| r.expand(ROUND).intersect(near));
    let Some(lit) = lit.filter(|r| r.is_positive()) else {
        p.rect_filled(screen, 0, dim);
        return;
    };
    for rect in [
        screen.with_max_y(lit.top()),
        screen.with_min_y(lit.bottom()),
        Rect::from_min_max(pos2(screen.left(), lit.top()), lit.left_bottom()),
        Rect::from_min_max(lit.right_top(), pos2(screen.right(), lit.bottom())),
    ] {
        p.rect_filled(rect, 0, dim);
    }
    if let Some(pose) = pose {
        beam(p, pose.lamp_at(), lit, pose.lamp);
    }
    p.rect_stroke(lit, 7, Stroke::new(RING, INK), StrokeKind::Outside);
    p.rect_stroke(lit, 7, Stroke::new(2.5, GOLD), StrokeKind::Outside);
}

/// The light of the lamp at `from` on `spot`: a faint cone to the sides
/// of `spot` that the lamp can see, fading on its way.
fn beam(p: &Painter, from: Pos2, spot: Rect, strong: f32) {
    let corners = [
        spot.left_top(),
        spot.right_top(),
        spot.right_bottom(),
        spot.left_bottom(),
    ];
    if spot.expand(2.0).contains(from) {
        return;
    }
    let [near, far] = [0.42, 0.11].map(|a| GOLD.gamma_multiply(a * strong));
    let mut mesh = Mesh::default();
    let mut sides = Vec::new();
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        // The side faces the lamp when the lamp is on its outer side.
        let (along, to) = (b - a, from - a);
        if along.x * to.y - along.y * to.x >= 0.0 {
            continue;
        }
        triangle(&mut mesh, [(from, near), (a, far), (b, far)]);
        sides.extend([a, b]);
    }
    // Its two outer sides fade over a point: a mesh has no smooth edge.
    let middle = (spot.center() - from).normalized();
    let turn = |to: Pos2| {
        let way = (to - from).normalized();
        middle.x * way.y - middle.y * way.x
    };
    sides.sort_by(|a, b| turn(*a).total_cmp(&turn(*b)));
    if let [first, .., last] = sides[..] {
        for (to, out) in [(first, 1.0), (last, -1.0)] {
            let off = (to - from).normalized().rot90() * out;
            let edge = [(from, near), (to, far), (to + off, Color32::TRANSPARENT)];
            triangle(&mut mesh, edge);
            let edge = [
                (from, near),
                (to + off, Color32::TRANSPARENT),
                (from + off, Color32::TRANSPARENT),
            ];
            triangle(&mut mesh, edge);
        }
    }
    p.add(mesh);
}

fn triangle(mesh: &mut Mesh, corners: [(Pos2, Color32); 3]) {
    let n = mesh.vertices.len() as u32;
    let uv = WHITE_UV;
    let vertices = corners.map(|(pos, color)| Vertex { pos, uv, color });
    mesh.vertices.extend(vertices);
    mesh.add_triangle(n, n + 1, n + 2);
}
