//! Two silhouettes that stay distinct at the smallest player size.
use super::{BLUE, C, Canvas, GOLD, INK, LIGHT, LILAC, MINT, PANEL, Target, ease};
use egui::{Shape, Stroke, Vec2, vec2};
use std::f32::consts::PI;

/// When in its scene the codes are found to match, and a run is approved:
/// as the second sentence says so.
const MATCH: f32 = 0.8;
const APPROVED: f32 = 0.86;

impl Canvas {
    fn laptop(&self, x: f32) -> Vec2 {
        let c = vec2(x, 122.);
        self.block(c, 189., 142., 13., LILAC);
        self.block(c, 183., 136., 11., INK);
        self.block(c, 165., 115., 6., PANEL);
        // An open, slightly foreshortened keyboard and a recessed trackpad.
        let deck = [(-92., 190.), (92., 190.), (111., 204.), (-111., 204.)];
        let corners = deck.map(|(dx, y)| self.at(vec2(x + dx, y)));
        self.p
            .add(Shape::convex_polygon(corners.to_vec(), LILAC, Stroke::NONE));
        for i in -8..=8 {
            self.block(vec2(x + i as f32 * 10., 194.), 8., 3., 1., PANEL);
        }
        self.block(vec2(x, 200.), 43., 5., 2., PANEL);
        self.block(vec2(x, 206.), 222., 7., 3., LIGHT);
        self.block(vec2(x, 204.), 35., 3., 1., LILAC);
        c
    }

    fn desktop(&self, x: f32) -> Vec2 {
        // A widescreen monitor on a stem, with its own keyboard and mouse.
        let c = vec2(x, 96.);
        self.block(vec2(x, 173.), 22., 26., 2., LIGHT);
        self.block(vec2(x, 166.), 22., 8., 1., BLUE);
        self.block(vec2(x, 185.), 78., 6., 3., LIGHT);
        self.block(c, 215., 136., 9., BLUE);
        self.block(c, 209., 130., 7., INK);
        self.block(c, 193., 115., 4., PANEL);
        self.dot(c + vec2(93., 62.), 1.8, MINT);
        self.block(vec2(x - 14., 203.), 132., 16., 4., LIGHT);
        for row in 0..3 {
            for col in 0..14 {
                if row == 2 && (4..=9).contains(&col) {
                    continue;
                }
                let key = vec2(x - 72.5 + col as f32 * 9., 199. + row as f32 * 4.);
                self.block(key, 7., 2.8, 0.8, PANEL);
            }
        }
        self.block(vec2(x - 14., 207.), 52., 2.8, 1., PANEL);
        self.block(vec2(x + 70., 202.), 15., 19., 7., LIGHT);
        self.block(vec2(x + 70., 198.), 2., 6., 1., PANEL);
        c
    }

    /// A button on a screen, lit in `color`.
    fn button(&self, c: Vec2, label: &str, color: C) {
        self.block(c, 76., 24., 6., color);
        self.word(c, label, 14., INK);
    }

    /// Pairing on the screen of computer `n`: the Desktop turns up on the
    /// Laptop, then both show the code, and that it matches.
    fn pairs(&self, n: usize, c: Vec2, t: f32) {
        if t > 0.52 {
            self.word(c, "473 926", 25., LIGHT);
            if t > MATCH {
                self.check(c + vec2(0., 32.), 13.);
            }
        } else if n == 1 {
            self.word(c, "Project Transfer", 15., LIGHT);
        } else if t > 0.3 {
            self.block(c, 149., 34., 6., INK);
            self.word(c - vec2(33., 0.), "Desktop", 14., LIGHT);
            self.block(c + vec2(42., 0.), 50., 22., 5., MINT);
            self.word(c + vec2(42., 0.), "Pair", 14., INK);
        } else {
            self.word(c, "Looking…", 14., C::GRAY);
        }
    }

    /// The Laptop's user ticks the Desktop, which then runs a command on
    /// the Laptop once they approve.
    fn lets_run(&self, n: usize, c: Vec2, t: f32) {
        let ticked = t > 0.42;
        if n == 1 {
            self.word(c - vec2(0., 12.), "Run tests", 19., LIGHT);
            let lit = if ticked { BLUE } else { C::GRAY };
            return self.button(c + vec2(0., 22.), "Run", lit);
        }
        self.word(c - vec2(0., 31.), "Run tests", 16., LIGHT);
        let row = c - vec2(0., 5.);
        self.block(row, 141., 26., 5., INK);
        self.word(row + vec2(10., 0.), "Desktop", 14., LIGHT);
        let tick = row - vec2(54., 0.);
        match ticked {
            true => self.check(tick, 8.),
            false => self.block(tick, 13., 13., 2., PANEL),
        }
        let asked = c + vec2(0., 29.);
        if t > APPROVED {
            self.check(asked, 13.);
        } else if t > 0.68 {
            self.button(asked, "Approve", LILAC);
        }
    }

    pub(super) fn computers(&self, target: Target, t: f32) {
        let wave = |x: f32| vec2(215. + 290. * x, 134. - 54. * (x * PI).sin());
        let note = target == Target::NoteSend;
        let pairing = target == Target::Nearby;
        let remote = target == Target::Remote;
        let folders = target == Target::FolderTable;
        for i in 0..36 {
            let x = i as f32 / 36.;
            self.dot(
                wave(x),
                2.,
                LILAC.lerp_to_gamma(BLUE, x).gamma_multiply(0.55),
            );
        }
        for (n, color) in [(0, LILAC), (1, BLUE)] {
            let side = n as f32 * 2. - 1.;
            let x = 360. + side * (219. + (1. - ease(t * 5.)) * 22.);
            let c = if n == 0 {
                self.laptop(x)
            } else {
                self.desktop(x)
            };
            let left = if n == 0 { -70. } else { -84. };
            for i in 0..3 {
                self.dot(c + vec2(left + 9. * i as f32, -46.), 2.5, color);
            }
            self.word(
                vec2(x, 232.),
                if n == 0 { "Laptop" } else { "Desktop" },
                16.,
                LIGHT,
            );
            if pairing {
                self.pairs(n, c, t);
            } else if remote {
                self.lets_run(n, c, t);
            } else if folders {
                self.block(c - vec2(18., 28.), 33., 12., 4., GOLD);
                self.block(c - vec2(0., 8.), 69., 36., 6., GOLD);
                self.word(
                    c + vec2(0., 33.),
                    if n == 0 { "~/Dev/site" } else { "D:/web/site" },
                    15.,
                    LIGHT,
                );
            } else {
                let labels = if note {
                    ["Plan", "Review", "Ship"]
                } else {
                    ["main.rs", "logo.svg", "notes.md"]
                };
                for (i, name) in labels.iter().enumerate() {
                    let line = c + vec2(0., i as f32 * 29. - 22.);
                    let stays = !note && i == 2;
                    let here = n == 0 || (!stays && t > 0.44 + 0.17 * i as f32);
                    self.block(line, 141., 24., 5., INK);
                    self.word(
                        line + vec2(8., 0.),
                        name,
                        14.,
                        if here { LIGHT } else { C::GRAY },
                    );
                    if here && !stays {
                        self.check(line - vec2(56., 0.), 8.);
                    } else {
                        self.block(line - vec2(56., 0.), 12., 12., 2., PANEL);
                    }
                }
            }
        }
        if pairing || folders {
            let c = vec2(360., 124.);
            for i in 0..3 {
                let r = (t * 2. + i as f32 / 3.).fract();
                self.p.circle_stroke(
                    self.at(c),
                    (32. + 65. * r) * self.unit,
                    Stroke::new(2. * self.unit, MINT.gamma_multiply(1. - r)),
                );
            }
            let grown = match pairing {
                true => ease((t - MATCH) * 6.),
                false => ease(0.3 + t * 2.),
            };
            if grown > 0. {
                self.check(c, 25. * grown);
            }
        } else {
            let count = if remote || note { 1 } else { 2 };
            for i in 0..count {
                // The other computer asks for a run, so that goes the other way.
                let x = match remote {
                    true => 1. - ease((t - 0.46) * 4.5),
                    false => ease((t - 0.05 - i as f32 * 0.17) * 2.),
                };
                if x == 0. || x == 1. {
                    continue;
                }
                let c = wave(x);
                let color = if note {
                    GOLD
                } else {
                    LILAC.lerp_to_gamma(BLUE, x)
                };
                self.glow(c, 52., color);
                self.block(c, 40., 49., 6., color);
                for j in 0..3 {
                    self.block(
                        c + vec2(-1., 8. * j as f32 - 8.),
                        22. - 4. * j as f32,
                        3.,
                        1.,
                        INK,
                    );
                }
            }
            let c = vec2(360., 155.);
            let (way, color, done) = match remote {
                true => (-1., LILAC, APPROVED),
                false => (1., BLUE, 0.72),
            };
            self.path(&[c - vec2(51., 0.), c + vec2(51., 0.)], 3., color);
            let head = [vec2(38., -12.), vec2(51., 0.), vec2(38., 12.)];
            self.path(&head.map(|v| c + vec2(way * v.x, v.y)), 3., color);
            if t > done {
                self.check(c + vec2(0., 38.), 16.);
            }
        }
    }
}
