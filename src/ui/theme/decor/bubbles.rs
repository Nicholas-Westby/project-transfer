//! Bubbles in blue glass. One translucent soap film, made once, catches
//! light at its rim and reflects two windows. The bright cluster fits in
//! the space left below the project list. Elsewhere the bubbles are faint
//! and spaced apart so even a white reflection stays within `strongest`.

use super::brush::tessellated;
use super::{Part, cache, pixels};
use crate::ui::theme::contrast::over;
use crate::ui::theme::{Look, hex, mix, visuals};
use egui::epaint::Mesh;
use egui::{
    Color32, ColorImage, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextureId, Vec2, pos2,
    vec2,
};

const LOOK: Look = Look::Bubbles;
const VEIL: f32 = 0.105;
const GLASS: [u32; 4] = [0x112142, 0x103449, 0x151B38, 0x26204A];
const SIDE: usize = 256;
const SMALL: usize = 48;
const WIDTH: usize = SIDE + SMALL;

/// A narrow band of reflected light with a softer edge.
fn gleam(distance: f32, width: f32) -> f32 {
    (1.0 - (distance / width).powi(2)).max(0.0).powi(2)
}

fn film() -> ColorImage {
    // A small version with broader highlights keeps the rim from
    // breaking into specks when the entire bubble spans a dozen pixels.
    let mut image = ColorImage::filled([WIDTH, SIDE], Color32::TRANSPARENT);
    paint_film(&mut image, 0, SIDE, 0.026);
    paint_film(&mut image, SIDE, SMALL, 0.1);
    image
}

fn paint_film(image: &mut ColorImage, start: usize, side: usize, width: f32) {
    let half = side as f32 / 2.0;
    let local = |i: usize| (i as f32 + 0.5 - half) / (half - 1.0);
    for y in 0..side {
        for x in 0..side {
            let p = vec2(local(x), local(y));
            let r = p.length();
            if r > 1.0 {
                continue;
            }
            // Turning the light around the rim shifts cyan through
            // violet to rose. Inside, a second arc echoes the far rim.
            let light = -0.65 * p.x - 0.76 * p.y;
            let across = 0.76 * p.x - 0.65 * p.y;
            let rim = gleam(r - 1.0 + width, width);
            let edge = r.powi(5);
            let arc = gleam(r - 0.86, 0.115) * (-light).max(0.0).powi(2);
            let cool = mix(hex(0x477FFF), hex(0x56FFE0), light.max(0.0));
            let warm = mix(hex(0x8C66FF), hex(0xFF86D8), (-light).max(0.0));
            let tint = mix(
                cool,
                warm,
                (0.48 - 0.7 * light + 0.42 * across).clamp(0.0, 1.0),
            );
            let tint = mix(tint, hex(0xFFCF99), arc);
            let window = gleam(r - 0.83, 0.083) * gleam(across, 0.46) * f32::from(light > 0.0);
            let dot = gleam((p - vec2(-0.14, -0.81)).length(), 0.071);
            let reflection = (1.6 * window + 1.35 * dot + 0.5 * rim + 0.3 * arc).min(1.0);
            let alpha = (0.035 + 0.5 * edge + arc + reflection).min(1.0);
            let coverage = ((1.0 - r) / width).min(1.0);
            image[(start + x, y)] =
                mix(tint, Color32::WHITE, reflection).gamma_multiply(alpha * coverage);
        }
    }
}

pub(super) fn texture(painter: &Painter) -> TextureId {
    cache::soft_texture(painter.ctx(), LOOK, "soap film", film).0
}

pub(super) fn bubble(mesh: &mut Mesh, at: Pos2, radius: f32, tint: Color32) {
    let rect = Rect::from_center_size(at, Vec2::splat(2.0 * radius));
    let split = SIDE as f32 / WIDTH as f32;
    let uv = if radius < 26.0 {
        Rect::from_min_max(pos2(split, 0.0), pos2(1.0, SMALL as f32 / SIDE as f32))
    } else {
        Rect::from_min_max(Pos2::ZERO, pos2(split, 1.0))
    };
    mesh.add_rect_with_uv(rect, uv, tint);
}

/// Only the list's unused foot gets full-strength highlights. Scale the
/// group as one so even a short window never cuts a bubble across a row.
fn cluster(room: Rect, tex: TextureId) -> Mesh {
    let mut mesh = Mesh::with_texture(tex);
    let scale = (room.width() / 220.0).min(room.height() / 320.0).min(1.25);
    let base = room.center_bottom();
    for (x, y, radius, tint) in [
        (-45.0, 101.0, 58.0, 0xABF8FF),
        (47.0, 191.0, 39.0, 0xFFD1FF),
        (-38.0, 251.0, 18.0, 0xACD8FF),
        (52.0, 56.0, 24.0, 0xE3DAFF),
        (-70.0, 205.0, 9.0, 0xFFDFEF),
        (13.0, 290.0, 11.0, 0xB9FFF1),
        (75.0, 121.0, 7.0, 0xA8DCFF),
        (-4.0, 24.0, 6.0, 0xFFDDFF),
    ] {
        bubble(
            &mut mesh,
            base + vec2(x, -y) * scale,
            radius * scale,
            hex(tint),
        );
    }
    mesh
}

fn glass(rect: Rect, ppp: f32) -> Mesh {
    let r = pixels::snap_rect(rect, ppp);
    let radius = visuals::form(LOOK).sheet_radius;
    let [nw, ne, sw, se] = GLASS.map(hex);
    let mut mesh = tessellated([Shape::rect_filled(r, radius, Color32::WHITE)], ppp);
    for v in &mut mesh.vertices {
        // Retain the coverage of the rounded corners.
        let t = ((v.pos - r.min) / r.size()).clamp(Vec2::ZERO, Vec2::splat(1.0));
        let top = mix(nw, ne, t.x);
        let bottom = mix(sw, se, t.x);
        v.color = mix(top, bottom, t.y).gamma_multiply(v.color.a() as f32 / 255.0);
    }
    let edge = Stroke::new(pixels::whole(1.0, ppp), hex(0x426687));
    let bevel = Shape::rect_stroke(r, radius, edge, StrokeKind::Inside);
    mesh.append(tessellated([bevel], ppp));
    mesh
}

/// Opposite corners of a sheet or the project view. A short window
/// shrinks both groups to keep their reflections from overlapping.
fn corners(r: Rect, tex: TextureId) -> Mesh {
    let mut mesh = Mesh::with_texture(tex);
    let tint = Color32::WHITE.gamma_multiply(VEIL);
    let scale = (r.width() / 480.0).min(r.height() / 300.0).min(1.0);
    for (dx, dy, radius) in [
        (96.0, 100.0, 82.0),
        (221.0, 39.0, 27.0),
        (49.0, 228.0, 22.0),
        (140.0, 218.0, 10.0),
    ] {
        bubble(
            &mut mesh,
            r.right_top() + vec2(-dx, dy) * scale,
            radius * scale,
            tint,
        );
    }
    for (dx, dy, radius) in [(68.0, 73.0, 55.0), (165.0, 44.0, 17.0), (41.0, 167.0, 12.0)] {
        bubble(
            &mut mesh,
            r.left_bottom() + vec2(dx, -dy) * scale,
            radius * scale,
            tint,
        );
    }
    mesh
}

pub fn part(part: Part, rect: Rect, painter: &Painter, content_end: f32) -> Vec<Shape> {
    let ctx = painter.ctx();
    match part {
        Part::Main | Part::Sheet => vec![
            cache::placed(ctx, LOOK, "glass", rect, glass),
            cache::placed(ctx, LOOK, "reflections", rect, |r, _| {
                corners(r, texture(painter))
            }),
        ],
        Part::List => {
            let room = Rect::from_min_max(pos2(rect.left(), content_end + 12.0), rect.max);
            if room.height() < 135.0 {
                return Vec::new();
            }
            vec![cache::placed(ctx, LOOK, "cluster", room, |r, _| {
                cluster(r, texture(painter))
            })]
        }
        Part::Bar | Part::Strip => Vec::new(),
    }
}

pub fn card(painter: &Painter, rect: Rect) {
    painter.add(cache::sized(
        painter.ctx(),
        LOOK,
        "sample",
        rect,
        |size, _| {
            let mut mesh = Mesh::with_texture(texture(painter));
            bubble(&mut mesh, pos2(size.x - 22.0, 35.0), 16.5, Color32::WHITE);
            bubble(&mut mesh, pos2(size.x - 32.0, 11.0), 6.0, hex(0xFFD7FF));
            mesh
        },
    ));
}

pub fn strongest() -> Vec<(&'static str, Color32)> {
    // Channel maxima of the four corners bound every point of the glass.
    let [r, g, b] = [16, 8, 0].map(|shift| {
        GLASS
            .map(|rgb| (rgb >> shift) as u8)
            .into_iter()
            .max()
            .unwrap()
    });
    let light = Color32::WHITE.gamma_multiply(VEIL);
    vec![(
        "a reflection on the glass",
        over(light, Color32::from_rgb(r, g, b)),
    )]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bright_cluster_stays_in_the_space_left_by_the_list() {
        let ctx = egui::Context::default();
        let r = Rect::from_min_size(pos2(0.0, 50.0), vec2(230.0, 600.0));
        super::super::tests::run(&ctx, |ui| {
            for end in [100.0, 370.0, 503.0, 560.0, 672.0] {
                let shapes = part(Part::List, r, ui.painter(), end);
                assert_eq!(shapes.is_empty(), end >= 560.0);
                for shape in shapes {
                    let area = shape.visual_bounding_rect();
                    assert!(
                        r.contains_rect(area) && area.top() >= end + 12.0,
                        "{area:?}"
                    );
                }
            }
        });
    }

    #[test]
    fn the_reflections_behind_text_never_stack() {
        for size in [vec2(125.0, 400.0), vec2(720.0, 180.0), vec2(1060.0, 800.0)] {
            let r = Rect::from_min_size(pos2(1.0, 23.0), size);
            let mesh = corners(r, TextureId::default());
            assert!(r.contains_rect(mesh.calc_bounds()));
            let mut seen = Vec::new();
            let (quads, rest) = mesh.vertices.as_chunks::<4>();
            assert!(rest.is_empty());
            for quad in quads {
                let mut bounds = Rect::NOTHING;
                for v in quad {
                    bounds.extend_with(v.pos);
                    assert_eq!(v.color, Color32::WHITE.gamma_multiply(VEIL));
                }
                assert!(seen.iter().all(|other| !bounds.intersects(*other)));
                seen.push(bounds);
            }
            assert!(!seen.is_empty());
        }
    }
}
