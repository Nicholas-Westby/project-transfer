//! Green screen: a phosphor monitor. Scanlines over every part, the
//! picture darkening toward the window's edges, and a phosphor glow under
//! filled buttons and round the control the keyboard is on; sheets glow
//! outside their edge (`visuals::form`). The accent is amber.
//!
//! The vignette and a scanline's dark rows only darken a dark ground,
//! which takes no contrast from light text; a scanline's lit rows and the
//! glows lighten it, so they are faint by rule (`strongest`).

use super::super::Palette;
use super::brush::{glow, quad};
use super::{Part, cache, pixels};
use crate::ui::theme::Look;
use crate::ui::theme::contrast::over;
use egui::epaint::Mesh;
use egui::{Color32, ColorImage, Painter, Pos2, Rect, Shape, pos2};

/// A scanline every this many points: lit rows of phosphor and a dark
/// gap, a pixel or more.
const SCAN: f32 = 3.0;
const LIT: f32 = 0.035;
const DARK: Color32 = Color32::from_black_alpha(54);
/// The vignette at the very edge of a part.
const EDGE: u8 = 86;
/// How far in the vignette reaches, in points.
const REACH: f32 = 96.0;
/// A glow's strength inside its rectangle; outside, half at most.
const GLOW: f32 = 0.14;
/// The glow round the control the keyboard is on, under its text.
const FOCUS: f32 = 0.07;

/// What the look draws for `part`, filling `rect`.
pub fn part(part: Part, rect: Rect, painter: &Painter, p: &Palette) -> Vec<Shape> {
    let ctx = painter.ctx();
    let tex = cache::texture(ctx, Look::GreenScreen, "scanlines", |ppp| {
        scanlines(ppp, p.ink)
    });
    let mut out = vec![cache::tile(painter, rect, tex, Pos2::ZERO, Color32::WHITE)];
    match part {
        Part::Main | Part::List => {
            out.push(cache::placed(
                ctx,
                Look::GreenScreen,
                part_name(part),
                rect,
                vignette,
            ));
        }
        // A sheet glows outside its edge (`visuals::form`), not under its text.
        Part::Sheet | Part::Bar | Part::Strip => {}
    }
    out
}

fn part_name(part: Part) -> &'static str {
    match part {
        Part::Main => "main vignette",
        _ => "list vignette",
    }
}

/// A tile `SCAN` points high, in whole pixels: lit rows in `ink`, then
/// a dark one at its foot.
fn scanlines(ppp: f32, ink: Color32) -> ColorImage {
    let tall = pixels::texels(SCAN, ppp).max(2);
    let dark = pixels::texels(SCAN / 3.0, ppp).min(tall - 1);
    let mut image = ColorImage::filled([1, tall], ink.gamma_multiply(LIT));
    for y in tall - dark..tall {
        image[(0, y)] = DARK;
    }
    image
}

/// Shadow coming in from each side of `rect`, fading to nothing `REACH`
/// points in.
fn vignette(rect: Rect, _ppp: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let edge = Color32::from_black_alpha(EDGE);
    let clear = Color32::TRANSPARENT;
    let inner = rect.shrink(REACH.min(rect.width() / 3.0).min(rect.height() / 3.0));
    let (o, i) = (super::brush::corners(rect), super::brush::corners(inner));
    for k in 0..4 {
        let n = (k + 1) % 4;
        quad(
            &mut mesh,
            [o[k], o[n], i[n], i[k]],
            [edge, edge, clear, clear],
        );
    }
    mesh
}

/// Under a filled button at `rect`: its amber glows on the glass.
pub fn under_button(rect: Rect, radius: u8, p: &Palette) -> Vec<Shape> {
    vec![glow(rect, radius, p.route.gamma_multiply(GLOW), 14.0)]
}

/// Under the control the keyboard is on.
pub fn focus(rect: Rect, radius: u8, p: &Palette) -> Vec<Shape> {
    vec![glow(
        rect.expand(3.0),
        radius,
        p.ink.gamma_multiply(FOCUS),
        8.0,
    )]
}

/// Scanlines on the theme's card.
pub fn card(painter: &Painter, rect: Rect) {
    let mut y = rect.top() + 2.0;
    while y < rect.bottom() {
        let r = Rect::from_min_max(pos2(rect.left(), y), pos2(rect.right(), y + 1.0));
        painter.rect_filled(r, 0, DARK);
        y += 3.0;
    }
}

/// The strongest colours drawn behind or beside text: a button's glow
/// just outside it, where it is half as strong, over the focus light,
/// over a scanline's lit row; and a menu's glow, on every part, as the
/// scanlines are. The vignette and the dark rows only darken.
pub fn strongest(p: &Palette) -> Vec<(&'static str, Color32)> {
    let lit = |bg| over(p.ink.gamma_multiply(LIT), bg);
    let beside = p.route.gamma_multiply(GLOW / 2.0);
    let focus = p.ink.gamma_multiply(FOCUS);
    let lights = |bg| over(beside, over(focus, lit(bg)));
    // From the colours given, not the form: the palette asks while it is
    // being made.
    let [_, menu] = crate::ui::theme::visuals::shadows(Look::GreenScreen, p.dark, p.route, p.ink);
    let menu = menu.color;
    let (bar, strip) = (p.bar(), p.strip);
    vec![
        ("the glows on the ground", lights(p.ground)),
        ("the glows on the surface", lights(p.surface)),
        ("the glows on the list", lights(p.list)),
        ("the glows on the bar", lights(bar)),
        ("the glows on the strip", lights(strip)),
        ("a menu's glow on the ground", over(menu, lit(p.ground))),
        ("a menu's glow on the surface", over(menu, lit(p.surface))),
        ("a menu's glow on the list", over(menu, lit(p.list))),
        ("a menu's glow on the bar", over(menu, lit(bar))),
        ("a menu's glow on the strip", over(menu, lit(strip))),
    ]
}
