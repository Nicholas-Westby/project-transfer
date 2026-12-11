//! Legal pad: yellow ruled paper. Pale blue rules as far apart as the
//! project list's rows, a pale red double margin line down the left of
//! the project view and of sheets, a dark binding strip with perforations
//! under the session bar, a perforated tear along the top of each sheet,
//! and a pen line under section headings, wobbling the same way each time.
//!
//! The rules lie under text, so they are pale by rule (`strongest`); the
//! margin lines, the binding and the tear lie in margins and rooms kept
//! for them, where no text is.

use super::super::Palette;
use super::brush::{polyline, quad, seed, wobbly};
use super::{Part, cache, pixels};
use crate::ui::theme::Look;
use crate::ui::theme::contrast::over;
use egui::epaint::Mesh;
use egui::{Color32, ColorImage, Context, Painter, Rect, Shape, pos2, vec2};

/// The project list's rows are this far apart: 30 points and the gap.
const ROW: f32 = 36.0;
const RULE: Color32 = Color32::from_rgb(0x5F, 0x99, 0xCC);
/// How strong a rule is over the paper.
const RULED: f32 = 0.17;
const MARGIN: Color32 = Color32::from_rgb(0xE0, 0x5A, 0x5A);
const BINDING: Color32 = Color32::from_rgb(0x4E, 0x35, 0x36);
/// The room the session bar keeps for the binding, in points.
pub const BAR_ROOM: i8 = 14;
/// How far the margin lines stand left of the content, which starts 28
/// points into the project view and 24 into a sheet.
const MARGIN_CLEAR: f32 = 12.0;

fn faded(c: Color32, t: f32) -> Color32 {
    c.gamma_multiply(t)
}

/// What the look draws for `part`, filling `rect`.
pub fn part(part: Part, rect: Rect, painter: &Painter, p: &Palette) -> Vec<Shape> {
    let ctx = painter.ctx();
    let rules = || {
        let tex = cache::texture(ctx, Look::LegalPad, "rules", rules);
        // A row's top on a rule: the list's rows start under its header.
        let origin = pos2(rect.left(), rect.top() + 18.0);
        cache::tile(painter, rect, tex, origin, Color32::WHITE)
    };
    match part {
        Part::Bar => vec![cache::placed(
            ctx,
            Look::LegalPad,
            "binding",
            rect,
            |r, ppp| binding(r, ppp, p),
        )],
        Part::List => vec![rules()],
        Part::Main => vec![rules(), margin(rect, 28.0, painter, "main margin")],
        Part::Sheet => vec![
            rules(),
            margin(rect, 24.0, painter, "sheet margin"),
            cache::placed(ctx, Look::LegalPad, "tear", rect, |r, ppp| tear(r, ppp, p)),
        ],
        Part::Strip => Vec::new(),
    }
}

/// One rule at the foot of a tile a row high, in whole pixels.
fn rules(ppp: f32) -> ColorImage {
    let tall = pixels::texels(ROW, ppp);
    let mut image = ColorImage::filled([1, tall], Color32::TRANSPARENT);
    image[(0, tall - 1)] = faded(RULE, RULED);
    image
}

/// Two thin red lines down the left margin of `rect`, whose content
/// starts `content` points in.
fn margin(rect: Rect, content: f32, painter: &Painter, name: &'static str) -> Shape {
    cache::placed(painter.ctx(), Look::LegalPad, name, rect, |r, ppp| {
        let mut mesh = Mesh::default();
        let hair = pixels::px(ppp);
        let at = content - MARGIN_CLEAR;
        for dx in [at - 3.0, at] {
            let x = pixels::snap(r.left() + dx, ppp);
            let c = faded(MARGIN, 0.75);
            let corners = [
                pos2(x, r.top()),
                pos2(x + hair, r.top()),
                pos2(x + hair, r.bottom()),
                pos2(x, r.bottom()),
            ];
            quad(&mut mesh, corners, [c; 4]);
        }
        mesh
    })
}

/// A dark strip along the foot of the session bar, in its room, punched
/// with a row of holes showing the paper.
fn binding(rect: Rect, ppp: f32, p: &Palette) -> Mesh {
    let mut mesh = Mesh::default();
    let room = f32::from(BAR_ROOM);
    let top = pixels::snap(rect.bottom() - room, ppp);
    let strip = Rect::from_min_max(pos2(rect.left(), top), rect.right_bottom());
    quad(&mut mesh, super::brush::corners(strip), [BINDING; 4]);
    // Distribute whole punches so neither end cuts a hole in half.
    let count = (rect.width() / 32.0).round().max(1.0);
    let every = rect.width() / count;
    let r = 3.0;
    for i in 0..count as usize {
        let x = rect.left() + every * (i as f32 + 0.5);
        circle(&mut mesh, pos2(x, strip.center().y), r, p.ground);
    }
    mesh
}

/// A filled circle as a fan of triangles.
fn circle(mesh: &mut Mesh, at: egui::Pos2, r: f32, c: Color32) {
    let first = mesh.vertices.len() as u32;
    mesh.colored_vertex(at, c);
    let n = 18;
    for i in 0..n {
        let a = std::f32::consts::TAU * i as f32 / n as f32;
        mesh.colored_vertex(at + vec2(a.cos(), a.sin()) * r, c);
    }
    for i in 0..n {
        mesh.add_triangle(first, first + 1 + i, first + 1 + (i + 1) % n);
    }
}

/// The top of a sheet, torn along a row of perforations: small holes
/// just under its top edge, in the margin above its title.
fn tear(rect: Rect, ppp: f32, p: &Palette) -> Mesh {
    let mut mesh = Mesh::default();
    let y = pixels::snap(rect.top() + 9.0, ppp);
    let every = pixels::whole(12.0, ppp);
    let hole = over(p.dim, p.ground);
    let mut x = rect.left() + 18.0;
    while x < rect.right() - 18.0 {
        circle(&mut mesh, pos2(x, y), 1.8, hole);
        x += every;
    }
    mesh
}

/// Under a section heading whose text is at `rect`: a pen line, in the
/// gap under it, the same wobble each time for a heading of its width.
pub fn heading(ctx: &Context, rect: Rect, p: &Palette) -> Vec<Shape> {
    let under = Rect::from_min_size(
        pos2(rect.left() - 1.0, rect.bottom() + 0.5),
        vec2(rect.width() + 7.0, 3.0),
    );
    let pen = faded(p.route, 0.85);
    vec![cache::sized(
        ctx,
        Look::LegalPad,
        "pen line",
        under,
        |size, ppp| {
            let s = seed(&[u64::from(size.x.to_bits()), 7]);
            let line = wobbly(pos2(0.0, 1.5), pos2(size.x, 2.0), 0.8, 9.0, s);
            let mut mesh = Mesh::default();
            polyline(&mut mesh, &line, 1.4, pen, ppp);
            mesh
        },
    )]
}

/// A hint of ruled paper on the theme's card.
pub fn card(painter: &Painter, rect: Rect) {
    let hair = pixels::whole(1.0, painter.pixels_per_point());
    let rule = egui::Stroke::new(hair, faded(RULE, 0.8));
    let mut y = rect.top() + 12.0;
    while y < rect.bottom() - 2.0 {
        painter.line_segment(
            [pos2(rect.left() + 2.0, y), pos2(rect.right() - 2.0, y)],
            rule,
        );
        y += 11.0;
    }
    let x = rect.left() + 6.0;
    painter.line_segment(
        [pos2(x, rect.top() + 1.0), pos2(x, rect.bottom() - 1.0)],
        egui::Stroke::new(hair, MARGIN),
    );
}

/// The strongest colour drawn behind text: a rule over the paper.
pub fn strongest(p: &Palette) -> Vec<(&'static str, Color32)> {
    let rule = faded(RULE, RULED);
    vec![
        ("a rule on the list", over(rule, p.list)),
        ("a rule on the paper", over(rule, p.surface)),
        ("a rule on the ground", over(rule, p.ground)),
    ]
}
