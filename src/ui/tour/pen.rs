//! What the guide is drawn with: shapes measured from the point between
//! its feet, in hundredths of its height.

use super::guide::INK;
use egui::epaint::{Mesh, PathShape, PathStroke, Vertex, WHITE_UV};
use egui::{Color32 as C, Painter, Pos2, Shape, Stroke, Vec2, vec2};

/// Draws in the guide's own measure.
pub(super) struct Pen<'a> {
    pub p: Option<&'a Painter>,
    pub feet: Pos2,
    pub unit: f32,
    /// What breathing lifts all but the legs by.
    pub lift: f32,
}

impl Pen<'_> {
    /// A point that stays on the ground.
    pub fn on(&self, at: Vec2) -> Pos2 {
        self.feet + at * self.unit
    }

    /// A point that breathes.
    pub fn up(&self, at: Vec2) -> Pos2 {
        self.on(at + vec2(0.0, self.lift))
    }

    pub fn add(&self, shape: impl Into<Shape>) {
        if let Some(p) = self.p {
            p.add(shape);
        }
    }

    pub fn edge(&self) -> f32 {
        (2.4 * self.unit).max(1.0)
    }

    /// The outline of a box with sides as round as the icon's.
    pub fn round(&self, middle: Vec2, size: Vec2, square: f32) -> Vec<Pos2> {
        let turn = |i: usize| i as f32 / 44.0 * std::f32::consts::TAU;
        let bend = |x: f32| x.signum() * x.abs().powf(2.0 / square);
        (0..44)
            .map(|i| {
                let (sin, cos) = turn(i).sin_cos();
                self.up(middle + 0.5 * size * vec2(bend(cos), bend(sin)))
            })
            .collect()
    }

    /// A box that goes from `top` to `foot`, with a dark edge.
    pub fn part(&self, middle: Vec2, size: Vec2, square: f32, [top, foot]: [C; 2]) {
        let around = self.round(middle, size, square);
        let (high, low) = around
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
        let shade = |y: f32| top.lerp_to_gamma(foot, (y - high) / (low - high).max(0.1));
        let mut fill = Mesh::default();
        let mut corner = |pos: Pos2| {
            fill.vertices.push(Vertex {
                pos,
                uv: WHITE_UV,
                color: shade(pos.y),
            });
        };
        corner(self.up(middle));
        around.iter().for_each(|p| corner(*p));
        let n = around.len() as u32;
        for i in 0..n {
            fill.add_triangle(0, 1 + i, 1 + (i + 1) % n);
        }
        self.add(fill);
        // Over the fill's steps, which have no soft edge of their own.
        self.add(PathShape::closed_line(
            around,
            PathStroke::new(self.edge(), INK),
        ));
    }

    /// A line with round ends.
    pub fn line(&self, points: &[Pos2], width: f32, color: C) {
        let width = (width * self.unit).max(0.8);
        for end in [points.first(), points.last()].into_iter().flatten() {
            self.add(Shape::circle_filled(*end, width / 2.0, color));
        }
        self.add(Shape::line(points.to_vec(), Stroke::new(width, color)));
    }

    /// A limb: a bright line in a dark edge.
    pub fn limb(&self, points: &[Pos2], width: f32, color: C) {
        self.line(points, width + 4.4, INK);
        self.line(points, width, color);
    }
}
