//! The marks on the player's buttons, drawn, as the bundled fonts have
//! none that match.

use egui::{Color32, Painter, Pos2, Shape, Stroke, vec2};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Icon {
    Play,
    Pause,
    Back,
    Next,
    Again,
    Sound,
    Muted,
}

/// How wide and tall they are.
pub(super) const SIZE: f32 = 12.0;

impl Icon {
    pub fn paint(self, p: &Painter, at: Pos2, color: Color32) {
        let to = |x: f32, y: f32| at + vec2(x, y);
        let fill = |points: Vec<Pos2>| {
            p.add(Shape::convex_polygon(points, color, Stroke::NONE));
        };
        let line = |points: Vec<Pos2>, width: f32| {
            p.add(Shape::line(points, Stroke::new(width, color)));
        };
        match self {
            Icon::Play => fill(vec![to(-3.5, -5.0), to(5.0, 0.0), to(-3.5, 5.0)]),
            Icon::Pause => {
                for x in [-2.8, 2.8] {
                    line(vec![to(x, -4.8), to(x, 4.8)], 2.6);
                }
            }
            Icon::Back | Icon::Next => {
                let way = if self == Icon::Next { 1.0 } else { -1.0 };
                fill(vec![
                    to(-4.5 * way, -4.5),
                    to(3.0 * way, 0.0),
                    to(-4.5 * way, 4.5),
                ]);
                line(vec![to(4.2 * way, -4.5), to(4.2 * way, 4.5)], 2.0);
            }
            Icon::Again => {
                let ring = (0..=20).map(|i| {
                    let turn = -0.9 + 5.0 * i as f32 / 20.0;
                    to(4.6 * turn.cos(), 4.6 * turn.sin())
                });
                line(ring.collect(), 1.7);
                fill(vec![to(0.3, -6.6), to(5.6, -4.8), to(1.7, -0.9)]);
            }
            Icon::Sound | Icon::Muted => {
                fill(vec![
                    to(-5.6, -1.9),
                    to(-3.2, -1.9),
                    to(-3.2, 1.9),
                    to(-5.6, 1.9),
                ]);
                fill(vec![
                    to(-3.4, -1.9),
                    to(0.2, -5.0),
                    to(0.2, 5.0),
                    to(-3.4, 1.9),
                ]);
                if self == Icon::Muted {
                    line(vec![to(2.2, -2.2), to(6.2, 2.2)], 1.5);
                    line(vec![to(2.2, 2.2), to(6.2, -2.2)], 1.5);
                    return;
                }
                for r in [2.6, 5.2] {
                    let wave = (0..=8).map(|i| {
                        let turn = -0.85 + 1.7 * i as f32 / 8.0;
                        to(0.8 + r * turn.cos(), r * turn.sin())
                    });
                    line(wave.collect(), 1.4);
                }
            }
        }
    }
}
