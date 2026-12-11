//! Anime: pastel cels in a deep indigo line, in general only (no show's
//! characters, art, logo or look). A sky shading from blue through
//! lavender to pink across the project view, a bold line round it and
//! four-pointed sparkles in its corners; screentone, dots in steps of
//! tone, deepening toward the foot of the project list and growing along
//! the session bar; white speed lines streaking across the band behind a
//! sheet's title, and a burst of them after a section heading that has
//! its row to itself; a sparkle at the shown project's corner. Sheets and
//! menus cast a flat cel shadow and are edged in the ink (`visuals::form`).
//!
//! The sky and the list's screentone lie under text, so each of their
//! colours is declared (`strongest`); the bar's screentone and the speed
//! lines are white, lighter than what they lie on. Sparkles lie in
//! margins and the shown row's room, over no text.

use super::super::Palette;
use super::brush::{corners, hash, quad, seed, tessellated};
use super::{Part, cache, pixels};
use crate::ui::theme::contrast::over;
use crate::ui::theme::{Look, visuals};
use egui::epaint::Mesh;
use egui::{Color32, Context, CornerRadius, Painter, Rect, Shape, Ui, Vec2, pos2, vec2};
use sky::{sky, sparkles, star};
use tone::tone;

#[path = "anime_sky.rs"]
mod sky;
#[path = "anime_tone.rs"]
mod tone;

/// Room kept under a sheet's title for its band to reach past it.
pub const TITLE_ROOM: f32 = 4.0;
const LOOK: Look = Look::Anime;
/// The sky from its top to its foot.
const SKY: [Color32; 3] = [
    Color32::from_rgb(0xCD, 0xE6, 0xFF),
    Color32::from_rgb(0xF0, 0xE9, 0xFF),
    Color32::from_rgb(0xFF, 0xDF, 0xEC),
];
/// The list's screentone, a deeper pink than the list, and how strong a
/// dot is at its middle.
const DOTS: Color32 = Color32::from_rgb(0xFF, 0xD3, 0xE5);
const INKED: f32 = 0.64;
const GLINT: Color32 = Color32::from_rgb(0xFF, 0xF2, 0xB0);
/// Screentone: how far apart its dots are, in points, and in how many
/// steps of tone it deepens.
const PERIOD: f32 = 8.0;
const STEPS: usize = 5;
const LIGHT: [&str; STEPS] = ["light 1", "light 2", "light 3", "light 4", "light 5"];
const DARK: [&str; STEPS] = ["dark 1", "dark 2", "dark 3", "dark 4", "dark 5"];
/// The bold line round the project view, in points.
const LINE: f32 = 2.0;

fn faded(c: Color32, t: f32) -> Color32 {
    c.gamma_multiply(t)
}

/// What the look draws for `part`, filling `rect`; `title` is where a
/// sheet's title is.
pub fn part(
    part: Part,
    rect: Rect,
    painter: &Painter,
    p: &Palette,
    title: Option<Rect>,
) -> Vec<Shape> {
    let ctx = painter.ctx();
    let ppp = ctx.pixels_per_point();
    let r = pixels::snap_rect(rect, ppp);
    match part {
        // White dots only lighten the bar, so its text keeps its contrast;
        // they gather at its right end, clear of the computers' names.
        Part::Bar => {
            let from = r.right() - r.width() * 0.4;
            tone(painter, r, from, true, &LIGHT, Color32::WHITE)
        }
        // The shade gathers toward the foot, as a cel's does, where a short
        // list has no rows; where rows lie on it, its dots are declared.
        Part::List => {
            let from = r.bottom() - r.height() * 0.45;
            tone(painter, r, from, false, &DARK, DOTS)
        }
        Part::Main => vec![
            cache::placed(ctx, LOOK, "sky", rect, |r, ppp| sky(r, p, ppp)),
            cache::placed(ctx, LOOK, "sparkles", rect, sparkles),
        ],
        Part::Sheet => match (title, p.band) {
            (Some(t), Some(band)) => {
                let bottom = pixels::snap(t.bottom() + TITLE_ROOM, ppp);
                let key = [r.min.x, r.min.y, r.max.x, r.max.y, bottom];
                let made = cache::mesh(ctx, LOOK, "title band", &key, |ppp| {
                    title_band(r, bottom, band.fill, ppp)
                });
                vec![Shape::Mesh(made)]
            }
            _ => Vec::new(),
        },
        Part::Strip => Vec::new(),
    }
}

/// A band from the top of a sheet at `r` down to `bottom`, its top
/// corners following the sheet's, crossed by white speed lines streaking
/// in from its right edge, a sparkle where they start.
fn title_band(r: Rect, bottom: f32, fill: Color32, ppp: f32) -> Mesh {
    let form = visuals::form(LOOK);
    let corner = (f32::from(form.sheet_radius) - visuals::edge(&form, ppp)).max(0.0) as u8;
    let top = CornerRadius {
        nw: corner,
        ne: corner,
        sw: 0,
        se: 0,
    };
    let band = Rect::from_min_max(r.min, pos2(r.right(), bottom));
    let mut mesh = tessellated([Shape::rect_filled(band, top, fill)], ppp);
    let s = seed(&[u64::from(r.width().to_bits()), 41]);
    let lines = 8;
    let clear = Color32::TRANSPARENT;
    for i in 0..lines {
        let h = |k: u64| hash(s.wrapping_add(i * 7 + k));
        let y = band.top() + 5.0 + (band.height() - 9.0) * (i as f32 + h(1) * 0.8) / lines as f32;
        let y = pixels::snap(y, ppp);
        let thick = pixels::whole(if h(2) > 0.6 { 2.0 } else { 1.0 }, ppp);
        let long = band.width() * (0.35 + 0.5 * h(3));
        let x = band.right() - long;
        let white = faded(Color32::WHITE, 0.95);
        let streak = Rect::from_min_max(pos2(x, y), pos2(band.right(), y + thick));
        quad(&mut mesh, corners(streak), [clear, white, white, clear]);
    }
    let spark = pos2(band.right() - 26.0, band.center().y - 2.0);
    mesh.append(tessellated(star(spark, 7.0, Color32::WHITE), ppp));
    mesh
}

/// After a section heading whose text is at `rect`, when it has its row
/// to itself: three speed lines streaking away from it in the accent,
/// fading as they go, within the room the heading is in.
pub fn heading(ui: &Ui, rect: Rect, p: &Palette) -> Vec<Shape> {
    if ui.layout().is_horizontal() {
        return Vec::new();
    }
    let from = rect.right() + 10.0;
    let to = (from + 64.0).min(ui.max_rect().right());
    if to - from < 12.0 {
        return Vec::new();
    }
    let ink = faded(p.route, 0.6);
    let room = Rect::from_min_max(pos2(from, rect.top()), pos2(to, rect.bottom()));
    vec![cache::sized(
        ui.ctx(),
        LOOK,
        "speed lines",
        room,
        |size, ppp| {
            let mut mesh = Mesh::default();
            let clear = Color32::TRANSPARENT;
            for (dy, long) in [(-4.0, 46.0), (0.0, 64.0), (4.0, 34.0)] {
                let to = size.x.min(long);
                if to < 12.0 {
                    continue;
                }
                let y = pixels::snap(size.y / 2.0 + dy, ppp);
                let line = Rect::from_min_max(pos2(0.0, y), pos2(to, y + pixels::px(ppp)));
                quad(&mut mesh, corners(line), [ink, clear, clear, ink]);
            }
            mesh
        },
    )]
}

/// At the shown project's row at `rect`: a sparkle in the accent on its
/// top right corner, in the room above it, clear of its text.
pub fn shown_row(ctx: &Context, rect: Rect, p: &Palette) -> Vec<Shape> {
    // A point's smoothed edge reaches past it: kept within the room.
    let long = 4.5;
    let at = pos2(rect.right() - 7.0, rect.top() + 2.0);
    let place = Rect::from_center_size(at, Vec2::splat(2.0 * long));
    let route = p.route;
    vec![cache::sized(
        ctx,
        LOOK,
        "row sparkle",
        place,
        |size, ppp| tessellated(star((size / 2.0).to_pos2(), long, route), ppp),
    )]
}

/// The sky, a sparkle and a corner of screentone on the theme's card.
pub fn card(painter: &Painter, rect: Rect) {
    let right = Rect::from_min_max(
        pos2(rect.left() + rect.width() * 0.58, rect.top()),
        rect.max,
    );
    let third = right.height() / 3.0;
    // Round where the card is: its top right and its foot right.
    let round = [(8, 0), (0, 0), (0, 8)];
    for (i, c) in SKY.into_iter().enumerate() {
        // Each but the last reaches a little into the next, so no seam
        // shows between them.
        let over = if i + 1 < SKY.len() { 0.5 } else { 0.0 };
        let band = Rect::from_min_size(
            right.left_top() + vec2(0.0, third * i as f32),
            vec2(right.width(), third + over),
        );
        let (ne, se) = round[i];
        let corner = CornerRadius {
            ne,
            se,
            ..CornerRadius::ZERO
        };
        painter.rect_filled(band, corner, c);
    }
    for s in star(right.center() + vec2(4.0, -8.0), 8.0, Color32::WHITE) {
        painter.add(s);
    }
    for i in 0..4 {
        for j in 0..3 {
            let at = right.right_bottom() - vec2(5.0 + 6.0 * i as f32, 5.0 + 6.0 * j as f32);
            painter.circle_filled(at, 1.6 - 0.3 * i as f32, Color32::WHITE);
        }
    }
}

/// The strongest colours drawn behind text and controls: each of the
/// sky's, and the middle of a dot of the list's deepest screentone.
pub fn strongest(p: &Palette) -> Vec<(&'static str, Color32)> {
    vec![
        ("the sky at the top of the project view", SKY[0]),
        ("the sky in the middle of the project view", SKY[1]),
        ("the sky at the foot of the project view", SKY[2]),
        ("screentone on the list", over(faded(DOTS, INKED), p.list)),
    ]
}
