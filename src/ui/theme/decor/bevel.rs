//! Light on the raised lip of a filled button. Only the padding catches
//! it, leaving the labelled face in the exact colour tested for contrast.
//! The lip recedes on press and gives way to the focus ring.

use super::{Look, cache, pixels};
use egui::epaint::Mesh;
use egui::{Color32, Context, Pos2, Rect, Shape, Vec2, vec2};
use std::f32::consts::FRAC_PI_2;

pub(super) fn raised(ctx: &Context, look: Look, rect: Rect, radius: u8) -> (Shape, Shape) {
    // All three grounds are dark. The shadow can only add contrast to
    // adjacent text and the button never moves its hit target.
    let drop = if look == Look::Denim { 2.5 } else { 1.5 };
    let step = pixels::whole(drop, ctx.pixels_per_point());
    let shadow = Shape::rect_filled(
        rect.translate(vec2(0.0, step)),
        radius,
        Color32::from_black_alpha(110),
    );
    let lip = cache::sized(ctx, look, "button bevel", rect, |size, ppp| {
        rim(size, f32::from(radius), look, ppp)
    });
    (shadow, lip)
}

fn rim(size: Vec2, radius: f32, look: Look, ppp: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let radius = radius.min(size.min_elem() / 2.0);
    let bounds = Rect::from_min_size(Pos2::ZERO, size);
    let centres = super::brush::corners(bounds.shrink(radius));
    // A fine glint, then a softer transition into the flat face.
    let (shine, shade) = match look {
        Look::Denim => (0.54, 0.34),
        Look::FutureNeon => (0.50, 0.22),
        _ => (0.78, 0.30),
    };
    let step = pixels::whole(1.0, ppp).min(radius / 3.0);
    let inset = [0.0, step, (step * 1.8).min(2.5), 3.5_f32.min(radius)];
    // Four concentric arcs per corner, joined all the way round with
    // strips. A straight side needs only its endpoints.
    const STEPS: u32 = 6;
    for (i, centre) in centres.into_iter().enumerate() {
        for j in 0..=STEPS {
            let angle = (i as f32 + 2.0 + j as f32 / STEPS as f32) * FRAC_PI_2;
            let normal = Vec2::angled(angle);
            let light = normal.dot(vec2(-0.36, -0.93));
            let c = if light > 0.0 {
                Color32::WHITE.gamma_multiply(shine * light)
            } else {
                Color32::BLACK.gamma_multiply(-shade * light)
            };
            for (d, strength) in inset.into_iter().zip([0.0, 1.0, 0.42, 0.0]) {
                mesh.colored_vertex(centre + normal * (radius - d), c.gamma_multiply(strength));
            }
        }
    }
    let count = mesh.vertices.len() as u32;
    for i in (0..count).step_by(4) {
        let next = (i + 4) % count;
        for k in 0..3 {
            let (a, b) = (i + k, next + k);
            mesh.add_triangle(a, b, b + 1);
            mesh.add_triangle(a, b + 1, a + 1);
        }
    }
    mesh
}
