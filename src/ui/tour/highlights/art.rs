//! Vector artwork in a 720 by 268 frame. Violet and cyan follow the
//! two computers from pairing through the last note.
mod computers;

use super::Target;
use egui::{
    Align2, Color32 as C, FontId, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, vec2,
};
use std::f32::consts::TAU;

const INK: C = C::from_rgb(13, 18, 40);
const PANEL: C = C::from_rgb(32, 43, 76);
const LIGHT: C = C::from_rgb(231, 242, 255);
const BLUE: C = C::from_rgb(92, 219, 255);
const MINT: C = C::from_rgb(105, 247, 197);
const LILAC: C = C::from_rgb(179, 153, 255);
const GOLD: C = C::from_rgb(255, 204, 115);

/// Draws the scene of `target` at `t`, from 0 to 1, as wide as `ui` and at
/// most `tall`.
pub(super) fn frame(ui: &mut Ui, tall: f32, target: Target, t: f32) {
    let wide = ui.available_width();
    let height = (wide * 268. / 720.).min(tall);
    let (rect, _) = ui.allocate_exact_size(vec2(wide, height), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 14, INK);
    let unit = (wide / 720.).min(height / 268.);
    let canvas = Canvas {
        p,
        origin: rect.center() - vec2(360., 134.) * unit,
        unit,
    };
    canvas.draw(target, t);
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

struct Canvas {
    p: Painter,
    origin: Pos2,
    unit: f32,
}

impl Canvas {
    fn at(&self, v: Vec2) -> Pos2 {
        self.origin + v * self.unit
    }

    fn block(&self, center: Vec2, w: f32, h: f32, r: f32, color: C) {
        self.p.rect_filled(
            Rect::from_center_size(self.at(center), vec2(w, h) * self.unit),
            r * self.unit,
            color,
        );
    }

    fn dot(&self, c: Vec2, r: f32, color: C) {
        self.p.circle_filled(self.at(c), r * self.unit, color);
    }

    fn path(&self, points: &[Vec2], width: f32, color: C) {
        let line = points.iter().map(|&v| self.at(v)).collect();
        self.p
            .add(Shape::line(line, Stroke::new(width * self.unit, color)));
    }

    fn word(&self, c: Vec2, label: &str, height: f32, color: C) {
        self.p.text(
            self.at(c),
            Align2::CENTER_CENTER,
            label,
            FontId::monospace(height * self.unit),
            color,
        );
    }

    fn check(&self, c: Vec2, size: f32) {
        self.dot(c, size, MINT);
        self.path(
            &[
                c + vec2(-0.5, 0.) * size,
                c + vec2(-0.12, 0.38) * size,
                c + vec2(0.5, -0.4) * size,
            ],
            size * 0.19,
            INK,
        );
    }

    /// Light that fades out towards its rim. Discs of it over each other
    /// would show as rings on a sharp screen.
    fn glow(&self, c: Vec2, r: f32, color: C) {
        const RIM: u32 = 48;
        let mut mesh = Mesh::default();
        mesh.colored_vertex(self.at(c), color.gamma_multiply(0.3));
        for i in 0..RIM {
            let way = Vec2::angled(TAU * i as f32 / RIM as f32);
            mesh.colored_vertex(self.at(c + way * r), C::TRANSPARENT);
            mesh.add_triangle(0, 1 + i, 1 + (i + 1) % RIM);
        }
        self.p.add(mesh);
    }

    fn draw(&self, target: Target, t: f32) {
        for (x, color) in [(145., LILAC), (575., BLUE)] {
            self.glow(vec2(x, 131.), 135., color);
        }
        for i in 0..33 {
            for j in 0..12 {
                let c = vec2(24. + 21. * i as f32, 18. + 21. * j as f32);
                let pulse = (i as f32 * 0.38 - TAU * t + j as f32 * 0.2).sin();
                self.dot(c, 1. + 0.4 * pulse, LIGHT.gamma_multiply(0.14));
            }
        }
        match target {
            Target::Kinds => self.chain(t),
            Target::Lines => self.compare(t),
            _ => self.computers(target, t),
        }
    }

    fn compare(&self, t: f32) {
        let split = ease((t - 0.28) * 3.);
        for n in [0, 1] {
            let at = vec2(360. + (n as f32 * 2. - 1.) * 155. * split, 134.);
            let color = if n == 0 { LILAC } else { BLUE };
            self.block(at, 282., 202., 12., color);
            self.block(at, 278., 198., 10., PANEL);
            self.word(
                at - vec2(0., 74.),
                if split == 0. {
                    "Preview"
                } else if n == 0 {
                    "Laptop"
                } else {
                    "Desktop"
                },
                17.,
                LIGHT,
            );
            for (i, line) in ["logo.svg", "main.rs", "notes.md"].iter().enumerate() {
                let c = at + vec2(0., i as f32 * 46. - 32.);
                let hit = i == 1 && t > 0.38;
                self.block(c, 242., 39., 7., if hit { color } else { INK });
                let file = if hit && t > 0.56 {
                    if n == 0 { "let x = 42;" } else { "let x = 12;" }
                } else {
                    line
                };
                self.word(c, file, 16., if hit { INK } else { LIGHT });
                if i == 2 && t > 0.16 {
                    self.block(c - vec2(98., 0.), 17., 17., 3., PANEL);
                } else {
                    self.check(c - vec2(98., 0.), 10.);
                }
            }
        }
    }

    fn chain(&self, t: f32) {
        let base = vec2(138., 132.);
        self.block(vec2(360., 132.), 444., 5., 2., PANEL);
        self.block(base + vec2(222. * t, 0.), 444. * t, 5., 2., MINT);
        for (i, name) in ["Build", "Test", "Deploy"].iter().enumerate() {
            let c = base + vec2(i as f32 * 222., 0.);
            let done = t > 0.2 + i as f32 * 0.34;
            let color = if done { MINT } else { LILAC };
            self.glow(c, 78., color);
            self.block(c, 155., 108., 14., color);
            self.block(c, 151., 104., 12., INK);
            self.word(c + vec2(0., 23.), name, 19., LIGHT);
            if done {
                self.check(c - vec2(0., 16.), 18.);
            } else {
                self.word(c - vec2(0., 16.), ">_", 25., color);
            }
        }
    }
}
