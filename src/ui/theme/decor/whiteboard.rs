//! Whiteboard: a white board on a pale grey wall. The project view and
//! the project list are boards in aluminium frames, grey plastic on their
//! corners; the view's has a tray along its foot with two markers and an
//! eraser on it. The boards are glossy, light falling from their top left
//! with a sheen across, and keep the ghosts of old writing that was wiped
//! off. The session bar and the activity strip are brushed aluminium
//! rails. Sheets are held up by two magnets and the shown project by a
//! small one, and section headings are underlined in purple marker: not
//! in the blue of links, so a heading is never taken for one.
//!
//! The ghosts and the board's shading lie under text, so they are faint
//! by rule (`strongest`); the sheen and the brushing only lighten what
//! they lie on. Frames, tray, markers and magnets lie in margins kept
//! free of text.

use super::super::Palette;
use super::brush::{hash, polyline, seed};
use super::{Part, cache, pixels};
use crate::ui::theme::contrast::over;
use crate::ui::theme::{Look, visuals};
use board::{MAGNET, bar_rail, frame, ghosts, gloss, magnet, strip_rail, tray};
use egui::epaint::Mesh;
use egui::{
    Color32, ColorImage, Context, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind,
    Vec2, pos2, vec2,
};

#[path = "whiteboard_board.rs"]
mod board;

/// The room the session bar keeps along its foot for its rail's lip.
pub const BAR_ROOM: i8 = 4;
const LOOK: Look = Look::Whiteboard;
const ALU: Color32 = Color32::from_rgb(0xC6, 0xCB, 0xD1);
const ALU_LIGHT: Color32 = Color32::from_rgb(0xF2, 0xF4, 0xF6);
const ALU_DARK: Color32 = Color32::from_rgb(0x97, 0x9E, 0xA6);
const CAP: Color32 = Color32::from_rgb(0x69, 0x79, 0x8D);
/// The board where the light reaches least, its foot on the right.
const SHADE: Color32 = Color32::from_rgb(0xE8, 0xEC, 0xF1);
/// How strong the ghost of wiped-off writing is at its strongest.
const GHOST: f32 = 0.033;
/// The frames' widths, in points.
const FRAME: f32 = 5.0;
const LIST_FRAME: f32 = 4.0;
/// The tile of the magnet pinning the shown row, in points.
const PIN: f32 = 12.0;
const RED: Color32 = Color32::from_rgb(0xD6, 0x45, 0x3D);
const BLUE: Color32 = Color32::from_rgb(0x2F, 0x6F, 0xD6);
/// The marker under headings: a colour that means nothing else here.
const PURPLE: Color32 = Color32::from_rgb(0x72, 0x43, 0xB6);
/// A tile of ghosts, in points: large, so it doesn't show repeating.
const TILE: usize = 256;

fn faded(c: Color32, t: f32) -> Color32 {
    c.gamma_multiply(t)
}

/// What the look draws for `part`, filling `rect`.
pub fn part(part: Part, rect: Rect, painter: &Painter, p: &Palette) -> Vec<Shape> {
    let ctx = painter.ctx();
    let ppp = ctx.pixels_per_point();
    let ghosts = |inner: Rect| {
        let tex = cache::soft_texture(ctx, LOOK, "ghosts", || ghosts(p.ink));
        cache::tile_soft(painter, inner, tex, Pos2::ZERO, Color32::WHITE)
    };
    let brushed = || {
        let tex = cache::texture(ctx, LOOK, "brushed", brushed);
        cache::tile(painter, rect, tex, rect.min, Color32::WHITE)
    };
    match part {
        Part::Bar => vec![
            brushed(),
            cache::placed(ctx, LOOK, "bar rail", rect, bar_rail),
        ],
        Part::Strip => vec![
            brushed(),
            cache::placed(ctx, LOOK, "tray rail", rect, strip_rail),
        ],
        Part::List => {
            let inner = pixels::snap_rect(rect, ppp).shrink(pixels::whole(LIST_FRAME, ppp));
            vec![
                ghosts(inner),
                cache::placed(ctx, LOOK, "list frame", rect, |r, ppp| {
                    frame(r, LIST_FRAME, 0, ppp)
                }),
            ]
        }
        Part::Main => {
            let radius = visuals::form(LOOK).sheet_radius;
            let inner = pixels::snap_rect(rect, ppp).shrink(pixels::whole(FRAME, ppp));
            vec![
                cache::placed(ctx, LOOK, "gloss", rect, gloss),
                ghosts(inner),
                cache::placed(ctx, LOOK, "board", rect, |r, ppp| {
                    let mut mesh = frame(r, FRAME, radius, ppp);
                    mesh.append(tray(r, p, ppp));
                    mesh
                }),
            ]
        }
        // Two magnets holding the sheet up by its top corners, in its
        // margin, each a magnet's middle 16 points in and 15 down.
        Part::Sheet => {
            let r = pixels::snap_rect(rect, ppp);
            [
                (r.left() + 16.0, RED, "red magnet"),
                (r.right() - 16.0, BLUE, "blue magnet"),
            ]
            .into_iter()
            .map(|(x, color, name)| {
                let tex = cache::texture(ctx, LOOK, name, |ppp| magnet(ppp, MAGNET, color));
                let side = tex.1[0] as f32 / ppp;
                let at = |v: f32| pixels::snap(v - MAGNET / 2.0, ppp);
                let min = pos2(at(x), at(r.top() + 16.0));
                let place = Rect::from_min_size(min, Vec2::splat(side));
                cache::tile(painter, place, tex, min, Color32::WHITE)
            })
            .collect()
        }
    }
}

/// Fine streaks of light along brushed metal, a texel to a pixel: each
/// row of pixels its own, broken here and there along it.
fn brushed(ppp: f32) -> ColorImage {
    let [w, h] = pixels::tile(vec2(192.0, 24.0), ppp);
    let mut image = ColorImage::filled([w, h], Color32::TRANSPARENT);
    let run = pixels::texels(16.0, ppp).max(1);
    for y in 0..h {
        let row = hash(seed(&[y as u64, 5]));
        for x in 0..w {
            let streak = hash(seed(&[y as u64, (x / run) as u64, 6]));
            let a = 0.06 + 0.16 * row * (0.5 + 0.5 * streak);
            image[(x, y)] = faded(Color32::WHITE, a);
        }
    }
    image
}

/// A small blue magnet pinning the shown row at `rect` by its top right
/// corner, over the edge into the room kept above it. It is no outline,
/// so the ring the keyboard puts round a row is never taken for it.
pub fn shown_row(painter: &Painter, rect: Rect) -> Vec<Shape> {
    let ctx = painter.ctx();
    let ppp = ctx.pixels_per_point();
    let tex = cache::texture(ctx, LOOK, "row magnet", |ppp| magnet(ppp, PIN, BLUE));
    let side = tex.1[0] as f32 / ppp;
    // The magnet's middle, half a point inside the row, as the tile keeps
    // room for its shadow round it (`magnet`).
    let middle = pos2(rect.right() - 14.0, rect.top() + 0.5);
    let scale = PIN / MAGNET;
    let min = pos2(
        pixels::snap(middle.x - MAGNET / 2.0 * scale, ppp),
        pixels::snap(middle.y - (MAGNET / 2.0 - 1.0) * scale, ppp),
    );
    let place = Rect::from_min_size(min, Vec2::splat(side));
    vec![cache::tile(painter, place, tex, min, Color32::WHITE)]
}

/// Under a section heading whose text is at `rect`: a stroke of purple
/// marker, in the gap under it, rising a little to the right.
pub fn heading(ctx: &Context, rect: Rect) -> Vec<Shape> {
    let under = Rect::from_min_size(
        pos2(rect.left() - 1.0, rect.bottom() + 0.5),
        vec2(rect.width() + 8.0, 4.0),
    );
    let ink = faded(PURPLE, 0.85);
    vec![cache::sized(
        ctx,
        LOOK,
        "marker line",
        under,
        |size, ppp| {
            let s = seed(&[u64::from(size.x.to_bits()), 32]);
            let n = (size.x / 14.0).ceil().max(2.0) as usize;
            let points: Vec<Pos2> = (0..=n)
                .map(|i| {
                    let t = i as f32 / n as f32;
                    let wobble = (hash(s.wrapping_add(i as u64)) - 0.5) * 0.6;
                    pos2(size.x * t, 2.6 - 1.2 * t + wobble)
                })
                .collect();
            let mut mesh = Mesh::default();
            polyline(&mut mesh, &points, pixels::whole(2.0, ppp), ink, ppp);
            mesh
        },
    )]
}

/// A framed board with a magnet and a stroke of marker on the theme's
/// card, clear of the chip and the dots the card shows.
pub fn card(painter: &Painter, rect: Rect) {
    let ppp = painter.pixels_per_point();
    let board = Rect::from_min_max(
        pos2(rect.left() + rect.width() * 0.6, rect.top() + 7.0),
        pos2(rect.right() - 7.0, rect.bottom() - 22.0),
    );
    painter.rect_filled(board, CornerRadius::same(3), Color32::WHITE);
    painter.rect_stroke(
        board,
        CornerRadius::same(3),
        Stroke::new(pixels::whole(2.0, ppp), ALU),
        StrokeKind::Outside,
    );
    let scribble: Vec<Pos2> = (0..=8)
        .map(|i| {
            let t = i as f32 / 8.0;
            let x = board.left() + 5.0 + (board.width() - 10.0) * t;
            pos2(x, board.center().y + 2.0 + (t * 9.0).sin() * 3.0)
        })
        .collect();
    let marker = Stroke::new(pixels::whole(1.5, ppp), faded(PURPLE, 0.85));
    painter.add(Shape::line(scribble, marker));
    painter.circle_filled(board.left_top() + vec2(5.0, 1.0), 3.0, RED);
}

/// The strongest colours drawn behind text and controls: the board where
/// it is greyest, and the darkest texel of the ghosts of old writing, on
/// it and on the list's board. Filtering never goes past a texel.
pub fn strongest(p: &Palette) -> Vec<(&'static str, Color32)> {
    let tile = ghosts(p.ink);
    let darkest = tile.pixels().iter().max_by_key(|c| c.a());
    let ghost = darkest.copied().unwrap_or(Color32::TRANSPARENT);
    vec![
        ("the board at its greyest", SHADE),
        ("a ghost on the board", over(ghost, SHADE)),
        ("a ghost on the list", over(ghost, p.list)),
    ]
}
