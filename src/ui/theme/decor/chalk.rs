//! Chalkboard: chalk on a green board. Fine dust and eraser marks;
//! hand-drawn outlines, two wobbly passes with breaks in them, round
//! sheets, filled buttons and the shown project; a wooden ledge along the
//! window's foot with pieces of chalk on it, under the activity strip; a
//! chalk line under section headings.
//!
//! The dust lies under text, so it is faint by rule (`strongest`); the
//! outlines go round what they mark, outside it, and the ledge has its own
//! room under the strip.

use super::super::Palette;
use super::brush::{corners, hash, quad, seed, wobbly};
use super::{Part, cache, pixels};
use crate::ui::theme::Look;
use crate::ui::theme::contrast::over;
use egui::epaint::Mesh;
use egui::{Color32, ColorImage, Painter, Pos2, Rect, Shape, Vec2, pos2, vec2};

const CHALK: Color32 = Color32::from_rgb(0xF6, 0xF3, 0xE9);
/// The dust at its strongest, a speck of chalk, and a smudge's middle:
/// faint enough for every text colour to hold over it (`strongest`).
const SPECK: f32 = 0.08;
const SMUDGE: f32 = 0.022;
/// How many smudges and specks a tile has.
const SMUDGES: u64 = 9;
const SPECKS: u64 = 265;
/// A tile of dust, in points: large enough that it doesn't show repeating.
const TILE: f32 = 256.0;
const WOOD: Color32 = Color32::from_rgb(0xAC, 0x76, 0x4B);
const GRAIN: Color32 = Color32::from_rgb(0x5E, 0x3E, 0x26);
/// The room the activity strip keeps for the ledge, in points.
pub const LEDGE: i8 = 16;
pub const BAR_ROOM: i8 = 5;
/// How strong a chalk line is.
const LINE: f32 = 0.6;

fn faded(c: Color32, t: f32) -> Color32 {
    c.gamma_multiply(t)
}

/// What the look draws for `part`, filling `rect`.
pub fn part(part: Part, rect: Rect, painter: &Painter) -> Vec<Shape> {
    let ctx = painter.ctx();
    let dust = || {
        let tex = cache::soft_texture(ctx, Look::Chalkboard, "dust", dust);
        cache::tile_soft(painter, rect, tex, Pos2::ZERO, Color32::WHITE)
    };
    match part {
        Part::List | Part::Main => vec![dust()],
        Part::Sheet => vec![
            dust(),
            cache::sized(ctx, Look::Chalkboard, "sheet outline", rect, |size, ppp| {
                outline(Rect::from_min_size(Pos2::ZERO, size).shrink(6.0), ppp)
            }),
        ],
        Part::Strip => vec![cache::placed(ctx, Look::Chalkboard, "ledge", rect, ledge)],
        Part::Bar => vec![cache::placed(
            ctx,
            Look::Chalkboard,
            "rail",
            rect,
            |r, ppp| {
                let mut mesh = Mesh::default();
                let top = pixels::snap(r.bottom() - f32::from(BAR_ROOM), ppp);
                let rail = Rect::from_min_max(pos2(r.left(), top), r.max);
                quad(&mut mesh, corners(rail), [WOOD, WOOD, GRAIN, GRAIN]);
                mesh
            },
        )],
    }
}

/// Soft smudges of chalk and a few specks, placed by a fixed hash and
/// wrapping round the tile's edges so it tiles without a seam. A texel a
/// point, drawn smoothed: soft, it need not meet the pixels, so it is made
/// once, not again for each screen, nor 2048 texels across at 8x.
fn dust() -> ColorImage {
    let n = TILE as usize;
    let tile = TILE;
    let mut alpha = vec![0.0_f32; n * n];
    let wrap = |d: f32| {
        let d = d.rem_euclid(tile);
        d.min(tile - d)
    };
    for i in 0..SMUDGES {
        let h = |k: u64| hash(seed(&[i, k, 3]));
        let (cx, cy) = (h(1) * tile, h(2) * tile);
        // Wide, soft wipes, as a cloth leaves them.
        let long = 45.0 + h(3) * 50.0;
        let short = long * (0.2 + h(4) * 0.3);
        let (sin, cos) = (h(5) * std::f32::consts::PI).sin_cos();
        let peak = SMUDGE * (0.6 + 0.4 * h(6));
        // Out to twice its length, but within one tile: past half of it
        // either way a texel wraps round and would be counted twice.
        let reach = ((2.0 * long).ceil() as i64).min((n as i64 - 1) / 2);
        let (px, py) = (cx as i64, cy as i64);
        for y in py - reach..=py + reach {
            for x in px - reach..=px + reach {
                let (dx, dy) = (wrap(x as f32 - cx), wrap(y as f32 - cy));
                // Signs are lost by wrapping; a smudge leans either way.
                let along = (dx * cos + dy * sin) / long;
                let across = (-dx * sin + dy * cos) / short;
                let fall = (-(along * along + across * across)).exp();
                let at = y.rem_euclid(n as i64) as usize * n + x.rem_euclid(n as i64) as usize;
                alpha[at] += peak * fall;
            }
        }
    }
    for i in 0..SPECKS {
        let h = |k: u64| hash(seed(&[i, k, 4]));
        let (x, y) = ((h(1) * tile) as usize % n, (h(2) * tile) as usize % n);
        alpha[y * n + x] = SPECK * (0.6 + 0.4 * h(3));
    }
    let mut image = ColorImage::filled([n, n], Color32::TRANSPARENT);
    for (i, a) in alpha.into_iter().enumerate() {
        image[(i % n, i / n)] = faded(CHALK, a.min(SPECK));
    }
    image
}

/// A line of chalk from `a` to `b`: a quad per stretch, a little broken.
fn chalk_line(mesh: &mut Mesh, a: Pos2, b: Pos2, width: f32, s: u64) {
    let points = wobbly(a, b, 0.65, 12.0, s);
    for (i, pair) in points.windows(2).enumerate() {
        // Chalk skips now and then on the board.
        if hash(s ^ (i as u64 * 31)) < 0.12 {
            continue;
        }
        let (p, q) = (pair[0], pair[1]);
        let d = (q - p).normalized();
        let n = vec2(-d.y, d.x) * width / 2.0;
        let c = faded(CHALK, LINE * (0.75 + 0.25 * hash(s ^ i as u64)));
        quad(mesh, [p + n, q + n, q - n, p - n], [c; 4]);
    }
}

/// Two hand-drawn passes round `rect`, the same for the same size.
fn outline(rect: Rect, ppp: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let width = pixels::whole(1.1, ppp);
    let s = seed(&[
        rect.width().to_bits() as u64,
        rect.height().to_bits() as u64,
    ]);
    let c = corners(rect);
    for pass in 0..2u64 {
        let nudge = Vec2::splat(pass as f32 * 0.55);
        for k in 0..4 {
            let (a, b) = (c[k] + nudge, c[(k + 1) % 4] - nudge);
            chalk_line(
                &mut mesh,
                a,
                b,
                width,
                s.wrapping_add(pass * 101 + k as u64),
            );
        }
    }
    mesh
}

/// A wooden ledge in the strip's room at its foot, with chalk on it.
fn ledge(rect: Rect, ppp: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let top = pixels::snap(rect.bottom() - f32::from(LEDGE), ppp);
    let wood = Rect::from_min_max(pos2(rect.left(), top), rect.right_bottom());
    quad(&mut mesh, corners(wood), [WOOD, WOOD, GRAIN, GRAIN]);
    let hair = pixels::px(ppp);
    for (i, y) in [0.3, 0.55, 0.8].into_iter().enumerate() {
        let y = pixels::snap(wood.top() + wood.height() * y, ppp);
        let from = wood.left() + 40.0 * i as f32;
        let grain = [
            pos2(from, y),
            pos2(wood.right(), y),
            pos2(wood.right(), y + hair),
            pos2(from, y + hair),
        ];
        quad(&mut mesh, grain, [faded(GRAIN, 0.8); 4]);
    }
    let lip = [
        wood.left_top(),
        wood.right_top(),
        pos2(wood.right(), top + hair * 2.0),
        pos2(wood.left(), top + hair * 2.0),
    ];
    quad(&mut mesh, lip, [faded(CHALK, 0.25); 4]);
    for (x, long, c) in [
        (0.0, 32.0, CHALK),
        (39.0, 21.0, Color32::from_rgb(0xFF, 0xE2, 0x7A)),
        (64.0, 25.0, Color32::from_rgb(0xFF, 0xB0, 0xB5)),
    ] {
        let at = pos2(wood.center().x + wood.width() * 0.18 + x, top - 6.0);
        let piece = Rect::from_min_size(at, vec2(long, 6.0));
        let shade = crate::ui::theme::mix(c, GRAIN, 0.28);
        quad(&mut mesh, corners(piece), [c, c, shade, shade]);
        let end = Rect::from_min_size(at, vec2(2.0, 6.0));
        quad(&mut mesh, corners(pixels::snap_rect(end, ppp)), [shade; 4]);
    }
    mesh
}

/// Round a filled button at `rect`, outside it: chalk.
pub fn round_button(ctx: &egui::Context, rect: Rect) -> Vec<Shape> {
    let r = rect.expand(1.0);
    vec![cache::sized(
        ctx,
        Look::Chalkboard,
        "button outline",
        r,
        |size, ppp| outline(Rect::from_min_size(Pos2::ZERO, size), ppp),
    )]
}

/// Round the shown project's row at `rect`, outside it: chalk.
pub fn shown_row(ctx: &egui::Context, rect: Rect) -> Vec<Shape> {
    let r = rect.expand(1.5);
    vec![cache::sized(
        ctx,
        Look::Chalkboard,
        "row outline",
        r,
        |size, ppp| outline(Rect::from_min_size(Pos2::ZERO, size), ppp),
    )]
}

/// Under a section heading whose text is at `rect`: a chalk line, in the
/// gap under it, the same each time for a heading of its width.
pub fn heading(ctx: &egui::Context, rect: Rect) -> Vec<Shape> {
    let under = Rect::from_min_size(
        pos2(rect.left(), rect.bottom() + 0.5),
        vec2(rect.width() + 8.0, 3.0),
    );
    vec![cache::sized(
        ctx,
        Look::Chalkboard,
        "heading line",
        under,
        |size, ppp| {
            let mut mesh = Mesh::default();
            let s = seed(&[u64::from(size.x.to_bits()), 11]);
            let width = pixels::whole(1.5, ppp);
            chalk_line(&mut mesh, pos2(0.0, 1.5), pos2(size.x, 2.0), width, s);
            mesh
        },
    )]
}

/// Dust, a chalk line and the ledge on the theme's card.
pub fn card(painter: &Painter, rect: Rect) {
    let ledge = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 6.0), rect.right_bottom());
    painter.rect_filled(ledge, 0, WOOD);
    let piece = Rect::from_min_size(
        pos2(rect.right() - 30.0, ledge.top() - 3.0),
        vec2(14.0, 3.0),
    );
    painter.rect_filled(piece, 1, CHALK);
    for i in 0..18u64 {
        let x = rect.left() + 4.0 + hash(i) * (rect.width() - 8.0);
        let y = rect.top() + 4.0 + hash(i + 99) * (rect.height() - 14.0);
        painter.circle_filled(pos2(x, y), 0.7, faded(CHALK, 0.5));
    }
}

/// The strongest colour drawn behind text: a speck of dust at its
/// strongest.
pub fn strongest(p: &Palette) -> Vec<(&'static str, Color32)> {
    let speck = faded(CHALK, SPECK);
    vec![
        ("dust on the ground", over(speck, p.ground)),
        ("dust on the surface", over(speck, p.surface)),
        ("dust on the list", over(speck, p.list)),
    ]
}
