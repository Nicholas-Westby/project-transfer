//! A digital whiteboard. The canvas and the project list share a quiet
//! dot grid. The toolbar fades from mint to periwinkle.
use super::super::{Look, hex};
use super::{Part, brush, cache, pixels};
use egui::epaint::Mesh;
use egui::{Color32, ColorImage, Painter, Rect, Shape, pos2};

const LOOK: Look = Look::Whiteboard;
const DOT: Color32 = Color32::from_rgb(0xD8, 0xE0, 0xED);

/// A single cell at the display's density. Repeating a tiny texture keeps
/// the cost independent of the number of dots on screen.
fn cell(ppp: f32) -> ColorImage {
    let n = pixels::texels(20., ppp);
    let mut tile = ColorImage::filled([n, n], Color32::TRANSPARENT);
    let r = 0.9 * ppp;
    let center = (n / 2) as f32 - 0.5;
    for x in 0..n {
        for y in 0..n {
            let d = (x as f32 - center).hypot(y as f32 - center);
            tile[(x, y)] = DOT.gamma_multiply((r + 0.5 - d).clamp(0., 1.));
        }
    }
    tile
}

fn grid(painter: &Painter, rect: Rect) -> Shape {
    let dots = cache::texture(painter.ctx(), LOOK, "dots", cell);
    cache::tile(painter, rect, dots, rect.min, Color32::WHITE)
}

fn wash(r: Rect, _: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let mint = hex(0xD8F6EE);
    let lilac = hex(0xE4E6FF);
    brush::quad(
        &mut mesh,
        [
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
        ],
        [mint, lilac, lilac, mint],
    );
    mesh
}

pub fn part(part: Part, rect: Rect, painter: &Painter) -> Vec<Shape> {
    match part {
        Part::Bar => vec![cache::placed(painter.ctx(), LOOK, "wash", rect, wash)],
        Part::Main | Part::List => vec![grid(painter, rect)],
        Part::Strip | Part::Sheet => Vec::new(),
    }
}

pub fn card(painter: &Painter, rect: Rect) {
    painter.add(grid(painter, rect));
    let top = rect.top() + 11.;
    for (i, color) in [0x5342BC, 0x109B90, 0xFBAD54].into_iter().enumerate() {
        painter.circle_filled(
            pos2(rect.right() - 12. - i as f32 * 11., top),
            3.5,
            hex(color),
        );
    }
}

pub fn strongest() -> Vec<(&'static str, Color32)> {
    vec![
        ("a grid dot", DOT),
        ("toolbar mint", hex(0xD8F6EE)),
        ("toolbar lilac", hex(0xE4E6FF)),
    ]
}
