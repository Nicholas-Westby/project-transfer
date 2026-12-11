//! Future neon: a perspective grid floor in the project list and the
//! project view, fading to a horizon; a magenta-to-cyan line glowing
//! under the session bar and along the top of the project view; cyan
//! halos under filled buttons, round the shown project and round the
//! control the keyboard is on. Sheets and menus glow rather than cast a
//! grey shadow (`visuals::form`).
//!
//! What lies under text is faint by rule: the grid and the halos are
//! held to the strongest colours `strongest` names, which the contrast
//! test checks every text colour against. Where no text can be (the
//! bar's own room, the view's top margin) the light is full.

use super::super::Palette;
use super::brush::{glow, line, quad};
use super::{Part, cache, pixels};
use crate::ui::theme::Look;
use crate::ui::theme::contrast::over;
use egui::epaint::Mesh;
use egui::{Color32, Painter, Rect, Shape, pos2};

#[path = "neon_sunset.rs"]
mod sunset;

const MAGENTA: Color32 = Color32::from_rgb(0xFF, 0x4F, 0xD8);
const CYAN: Color32 = Color32::from_rgb(0x2D, 0xE2, 0xFF);
/// A halo's strength inside its rectangle; outside, half at most.
const HALO: f32 = 0.2;
/// The glow round the control the keyboard is on, under its text.
const FOCUS: f32 = 0.1;
/// The floor's lines at their strongest, near the viewer.
const ACROSS: f32 = 0.09;
const AWAY: f32 = 0.07;
/// How much of a part the floor takes, from its bottom.
const FLOOR: f32 = 0.42;
/// The room the session bar keeps for its line, in points.
pub const BAR_ROOM: i8 = 6;

fn faded(c: Color32, t: f32) -> Color32 {
    c.gamma_multiply(t)
}

/// What the look draws for `part`, filling `rect`.
pub fn part(part: Part, rect: Rect, painter: &Painter, content_end: f32) -> Vec<Shape> {
    let ctx = painter.ctx();
    match part {
        Part::Bar => vec![cache::placed(
            ctx,
            Look::FutureNeon,
            "bar line",
            rect,
            bar_line,
        )],
        Part::List => {
            let mut scene = vec![cache::placed(
                ctx,
                Look::FutureNeon,
                "list floor",
                rect,
                floor,
            )];
            scene.extend(sunset::sky(ctx, rect, content_end));
            scene
        }
        Part::Main => vec![
            cache::placed(ctx, Look::FutureNeon, "main floor", rect, floor),
            cache::placed(ctx, Look::FutureNeon, "main trim", rect, trim),
        ],
        Part::Strip | Part::Sheet => Vec::new(),
    }
}

/// A line of light across the bottom of the session bar, in its room:
/// magenta at the left, cyan at the right, with a soft glow either side.
fn bar_line(rect: Rect, ppp: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let room = f32::from(BAR_ROOM);
    let mid = pixels::snap(rect.bottom() - room / 2.0, ppp);
    let core = pixels::whole(2.0, ppp);
    let (l, r) = (rect.left(), rect.right());
    let band = |mesh: &mut Mesh, top: f32, bottom: f32, a: [f32; 2]| {
        let c = |c: Color32, a: f32| faded(c, a);
        quad(
            mesh,
            [pos2(l, top), pos2(r, top), pos2(r, bottom), pos2(l, bottom)],
            [
                c(MAGENTA, a[0]),
                c(CYAN, a[0]),
                c(CYAN, a[1]),
                c(MAGENTA, a[1]),
            ],
        );
    };
    let top = pixels::snap(mid - core / 2.0, ppp);
    let bottom = top + core;
    band(&mut mesh, rect.bottom() - room, top, [0.0, 0.45]);
    band(&mut mesh, top, bottom, [1.0, 1.0]);
    band(&mut mesh, bottom, rect.bottom(), [0.45, 0.0]);
    mesh
}

/// The same line, shorter, along the top of the project view inside its
/// margin, where no text is.
fn trim(rect: Rect, ppp: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let y = pixels::snap(rect.top() + 6.0, ppp);
    let w = pixels::whole(1.5, ppp);
    let (l, r) = (rect.left() + 24.0, rect.right() - 24.0);
    let fade = |c: Color32, a: f32| faded(c, a);
    quad(
        &mut mesh,
        [pos2(l, y - 4.0), pos2(r, y - 4.0), pos2(r, y), pos2(l, y)],
        [
            Color32::TRANSPARENT,
            Color32::TRANSPARENT,
            fade(CYAN, 0.35),
            fade(MAGENTA, 0.35),
        ],
    );
    quad(
        &mut mesh,
        [pos2(l, y), pos2(r, y), pos2(r, y + w), pos2(l, y + w)],
        [MAGENTA, CYAN, CYAN, MAGENTA],
    );
    quad(
        &mut mesh,
        [
            pos2(l, y + w),
            pos2(r, y + w),
            pos2(r, y + w + 5.0),
            pos2(l, y + w + 5.0),
        ],
        [
            fade(MAGENTA, 0.35),
            fade(CYAN, 0.35),
            Color32::TRANSPARENT,
            Color32::TRANSPARENT,
        ],
    );
    mesh
}

/// A grid floor running to a horizon across the lower part of `rect`:
/// lines across it closer together toward the horizon, lines away from
/// the viewer meeting at a point above it, both fading into the distance.
fn floor(rect: Rect, ppp: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let deep = rect.height() * FLOOR;
    let horizon = rect.bottom() - deep;
    let hair = pixels::px(ppp);
    let rows = 10;
    for i in 1..=rows {
        let t = i as f32 / rows as f32;
        let y = pixels::snap(horizon + deep * t.powf(1.8), ppp);
        let c = faded(MAGENTA, ACROSS * t);
        let corners = [
            pos2(rect.left(), y),
            pos2(rect.right(), y),
            pos2(rect.right(), y + hair),
            pos2(rect.left(), y + hair),
        ];
        quad(&mut mesh, corners, [c; 4]);
    }
    let spacing = (rect.width() / 7.0).max(40.0);
    let middle = rect.center().x;
    let reach = (rect.width() / spacing).ceil() as i32 + 4;
    for k in -reach..=reach {
        let bottom = middle + k as f32 * spacing;
        let top = middle + k as f32 * spacing * 0.12;
        let ends = (pos2(top, horizon), pos2(bottom, rect.bottom()));
        let near = faded(CYAN, AWAY);
        line(&mut mesh, ends, hair, (Color32::TRANSPARENT, near), ppp);
    }
    mesh
}

/// Under a filled button at `rect`: a cyan halo.
pub fn under_button(rect: Rect, radius: u8) -> Vec<Shape> {
    vec![glow(rect, radius, faded(CYAN, HALO), 14.0)]
}

/// Round the shown project's row at `rect`: a halo under it, as a
/// button's, and a glow round the bar that marks it (`marks::bar`). The
/// glow reaches no further in than the row's padding, short of its text.
pub fn shown_row(rect: Rect, radius: u8) -> (Vec<Shape>, Vec<Shape>) {
    let bar = crate::ui::marks::bar_rect(rect);
    let under = vec![glow(rect, radius, faded(CYAN, HALO), 12.0)];
    let over = vec![glow(bar.expand(1.0), 2, faded(CYAN, 0.55), 6.0)];
    (under, over)
}

/// Under the control the keyboard is on, at `rect`: a faint cyan light.
pub fn focus(rect: Rect, radius: u8) -> Vec<Shape> {
    vec![glow(rect.expand(3.0), radius, faded(CYAN, FOCUS), 8.0)]
}

/// A hint of the floor on the theme's card.
pub fn card(painter: &Painter, rect: Rect) {
    let ppp = painter.pixels_per_point();
    let base = rect.bottom() - 4.0;
    let horizon = rect.bottom() - 22.0;
    painter.circle_filled(pos2(rect.right() - 20.0, horizon - 9.0), 9.0, MAGENTA);
    let stroke = |c: Color32| egui::Stroke::new(pixels::whole(1.0, ppp), c);
    for k in -3..=3 {
        let x = rect.center().x + k as f32 * 22.0;
        let top = rect.center().x + k as f32 * 4.0;
        let ends = [pos2(top, horizon), pos2(x, base)];
        painter.line_segment(ends, stroke(faded(CYAN, 0.55)));
    }
    for y in [horizon + 6.0, horizon + 13.0] {
        let ends = [pos2(rect.left() + 4.0, y), pos2(rect.right() - 4.0, y)];
        painter.line_segment(ends, stroke(faded(MAGENTA, 0.6)));
    }
    let top = [
        pos2(rect.left() + 8.0, rect.top() + 3.0),
        pos2(rect.right() - 8.0, rect.top() + 3.0),
    ];
    painter.line_segment(top, egui::Stroke::new(pixels::whole(1.5, ppp), MAGENTA));
}

/// The strongest colours drawn behind or beside text: a halo just
/// outside a button or the shown row, where it is half as strong as
/// inside; the focus light inside its rectangle; the floor where its
/// lines cross, nearest the viewer; a menu's glow. A halo, the focus light
/// and a menu go wherever a control or a menu is, on every part.
pub fn strongest(p: &Palette) -> Vec<(&'static str, Color32)> {
    let beside = faded(CYAN, HALO / 2.0);
    // From the colours given, not the form: the palette asks while it is
    // being made.
    let [_, menu] = crate::ui::theme::visuals::shadows(Look::FutureNeon, p.dark, p.route, p.ink);
    let menu = menu.color;
    let crossing = |bg| over(faded(CYAN, AWAY), over(faded(MAGENTA, ACROSS), bg));
    let focus = faded(CYAN, FOCUS);
    let (bar, strip) = (p.bar(), p.strip);
    vec![
        ("a halo on the ground", over(beside, p.ground)),
        ("a halo on the surface", over(beside, p.surface)),
        ("a halo on the list", over(beside, p.list)),
        ("a halo on the bar", over(beside, bar)),
        ("a halo on the strip", over(beside, strip)),
        ("the focus light on the ground", over(focus, p.ground)),
        ("the focus light on the surface", over(focus, p.surface)),
        ("the focus light on the list", over(focus, p.list)),
        ("the focus light on the bar", over(focus, bar)),
        ("the focus light on the strip", over(focus, strip)),
        ("the floor in the list", crossing(p.list)),
        ("the floor in the project view", crossing(p.surface)),
        ("a menu's glow on the ground", over(menu, p.ground)),
        ("a menu's glow on the surface", over(menu, p.surface)),
        ("a menu's glow on the list", over(menu, p.list)),
        ("a menu's glow on the bar", over(menu, bar)),
        ("a menu's glow on the strip", over(menu, strip)),
    ]
}
