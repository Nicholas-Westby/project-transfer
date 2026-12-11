//! Anime's sky across the project view, with the bold line round it, and
//! its sparkles: four-pointed stars, two thin diamonds crossed.

use super::super::brush::{quad, tessellated};
use super::super::pixels;
use super::{GLINT, LINE, LOOK, SKY};
use crate::ui::theme::{Palette, visuals};
use egui::epaint::Mesh;
use egui::{Color32, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};

/// The sky across the project view at `rect`, round its corners, and the
/// bold line round it. Its ends are plain bands, round at their outer
/// corners as the view is (egui rounds a corner by half a band's height
/// at most, so each is twice as tall), with the shading laid square over
/// their inner halves.
pub(super) fn sky(rect: Rect, p: &Palette, ppp: f32) -> Mesh {
    let r = pixels::snap_rect(rect, ppp);
    let round = visuals::form(LOOK).sheet_radius;
    let bend = f32::from(round);
    let [top, mid, foot] = SKY;
    let cap = |a: f32, b: f32, c: CornerRadius, color| {
        let band = Rect::from_min_max(pos2(r.left(), a), pos2(r.right(), b));
        Shape::rect_filled(band, c, color)
    };
    let upper = CornerRadius {
        nw: round,
        ne: round,
        sw: 0,
        se: 0,
    };
    let lower = CornerRadius {
        nw: 0,
        ne: 0,
        sw: round,
        se: round,
    };
    let (a, b) = (r.top() + bend, r.bottom() - bend);
    let mut mesh = tessellated(
        [
            cap(r.top(), (a + bend).min(r.bottom()), upper, top),
            cap((b - bend).max(r.top()), r.bottom(), lower, foot),
        ],
        ppp,
    );
    if b > a {
        let m = (a + b) / 2.0;
        let band = |y0: f32, y1: f32| {
            [
                pos2(r.left(), y0),
                pos2(r.right(), y0),
                pos2(r.right(), y1),
                pos2(r.left(), y1),
            ]
        };
        quad(&mut mesh, band(a, m), [top, top, mid, mid]);
        quad(&mut mesh, band(m, b), [mid, mid, foot, foot]);
    }
    // The white cels only lighten the sky behind the dark lettering.
    if r.width() >= 350.0 && r.height() >= 220.0 {
        mesh.append(clouds(r, ppp));
    }
    let line = Stroke::new(pixels::whole(LINE, ppp), p.ink);
    let edge = Shape::rect_stroke(r, CornerRadius::same(round), line, StrokeKind::Inside);
    mesh.append(tessellated([edge], ppp));
    mesh
}

/// Low, overlapping banks of cloud, flat on the underside.
fn clouds(r: Rect, ppp: f32) -> Mesh {
    let mut clouds = Vec::new();
    for (base, scale) in [
        (r.right_top() + vec2(-202.0, 85.0), 1.0),
        (r.left_bottom() + vec2(12.0, -40.0), 0.7),
    ] {
        for (x, radius) in [(30.0, 22.0), (82.0, 46.0), (138.0, 30.0), (173.0, 12.0)] {
            let tops = (0..=16)
                .map(|i| {
                    let angle = std::f32::consts::PI * (1.0 + i as f32 / 16.0);
                    let offset = vec2(x, 0.0) + Vec2::angled(angle) * radius;
                    base + offset * scale
                })
                .collect();
            let color = Color32::WHITE.gamma_multiply(0.53);
            clouds.push(Shape::convex_polygon(tops, color, Stroke::NONE));
        }
    }
    tessellated(clouds, ppp)
}

/// A four-pointed star at `at`, `long` from its middle to its points: two
/// thin diamonds crossed.
pub(super) fn star(at: Pos2, long: f32, color: Color32) -> [Shape; 2] {
    let thin = long * 0.3;
    let diamond = |a: Vec2, b: Vec2| {
        Shape::convex_polygon(vec![at + a, at + b, at - a, at - b], color, Stroke::NONE)
    };
    [
        diamond(vec2(0.0, -long), vec2(thin, 0.0)),
        diamond(vec2(long, 0.0), vec2(0.0, thin)),
    ]
}

/// A few sparkles in the project view's top right and foot left corners,
/// in its margins, white with a glint of gold.
pub(super) fn sparkles(rect: Rect, ppp: f32) -> Mesh {
    let r = pixels::snap_rect(rect, ppp);
    let mut shapes = Vec::new();
    let at = [
        (r.right_top() + vec2(-15.0, 11.0), 8.0),
        (r.right_top() + vec2(-31.0, 6.0), 4.0),
        (r.left_bottom() + vec2(14.0, -11.0), 6.5),
        (r.left_bottom() + vec2(27.0, -6.0), 3.5),
    ];
    for (place, long) in at {
        shapes.extend(star(place, long, Color32::WHITE));
        shapes.push(Shape::circle_filled(place, long * 0.18, GLINT));
    }
    shapes.push(Shape::circle_filled(
        r.right_top() + vec2(-24.0, 17.0),
        1.2,
        Color32::WHITE,
    ));
    tessellated(shapes, ppp)
}
