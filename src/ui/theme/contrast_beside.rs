//! What an edge is seen against just outside a sheet or a menu: the
//! window as it is or dimmed, under the shadow or glow the frame casts,
//! and each blend at either extreme the renderer may round it to.

use super::super::Palette;
use super::over;
use egui::Color32;
use egui::epaint::Shadow;

/// How much of `shadow` lies just outside a frame on the side that gets
/// most of it. A blur fades across `blur` points, half strength where its
/// rectangle ends, and that rectangle is the frame's, moved by `offset` and
/// grown by `spread`. A shadow without blur is flat: drawn as part of the
/// edge it continues, it is not what the edge is seen against.
fn most(shadow: &Shadow) -> f32 {
    if shadow.blur == 0 {
        return 0.0;
    }
    let moved = shadow.offset[0]
        .unsigned_abs()
        .max(shadow.offset[1].unsigned_abs());
    let reach = f32::from(moved) + f32::from(shadow.spread);
    (0.5 + reach / f32::from(shadow.blur)).min(1.0)
}

/// What lies just outside a frame with `shadow` over `under`: `under`
/// itself, where the shadow fades out round a corner, and under the most
/// of it any side gets. An edge's contrast is lowest against one of them.
pub fn beside(shadow: &Shadow, under: Color32) -> [Color32; 2] {
    [
        under,
        over(shadow.color.gamma_multiply(most(shadow)), under),
    ]
}

/// What a colour the renderer blends, which `over` works out as `c`, may
/// come out as on screen, at either extreme: the GPU rounds each channel
/// its own way, a unit either side (a rib of Denim's twill that `over`
/// makes 32466A is drawn 32476A in places).
pub fn rounded(c: Color32) -> [Color32; 2] {
    let by = |d: i16| {
        let f = |v: u8| (i16::from(v) + d).clamp(0, 255) as u8;
        Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
    };
    [by(-1), by(1)]
}

/// Each of `parts` beside a frame with `shadow`, named, as it is and under
/// the most of the shadow; each blend at either extreme it may be drawn as
/// (`rounded`). `parts` are blends already when `dimmed`.
fn named(parts: Vec<(&str, Color32)>, shadow: &Shadow, dimmed: bool) -> Vec<(String, Color32)> {
    let mut out = Vec::new();
    for (name, under) in parts {
        let [bare, shaded] = beside(shadow, under);
        let bare = if dimmed {
            rounded(bare).to_vec()
        } else {
            vec![bare]
        };
        out.extend(bare.into_iter().map(|c| (name.to_string(), c)));
        let name = format!("{name} under the most of its shadow");
        out.extend(rounded(shaded).map(|c| (name.clone(), c)));
    }
    out
}

/// What lies just outside a sheet's edge: every part of the window, a
/// sheet's top crosses the session bar in a short window, dimmed behind
/// the sheet and under its shadow or glow.
pub fn beside_sheet(p: &Palette, shadow: &Shadow) -> Vec<(String, Color32)> {
    let parts = [
        ("the dimmed ground", p.ground),
        ("the dimmed surface", p.surface),
        ("the dimmed session bar", p.bar),
        ("the dimmed project list", p.list),
        ("the dimmed activity strip", p.strip),
    ];
    let dimmed = parts.map(|(name, c)| (name, over(p.dim, c)));
    named(dimmed.to_vec(), shadow, true)
}

/// What lies just outside a menu's or a tooltip's outline: the window as
/// it is, wherever one opens, under its shadow or glow.
pub fn beside_menu(p: &Palette, shadow: &Shadow) -> Vec<(String, Color32)> {
    let mut parts = vec![
        ("the ground", p.ground),
        ("the surface", p.surface),
        ("a control", p.control),
        ("the session bar", p.bar),
        ("the project list", p.list),
        ("the activity strip", p.strip),
        ("a field", p.field),
        ("the shown row", p.shown.fill),
    ];
    parts.extend(p.band.map(|b| ("a title band", b.fill)));
    parts.extend(p.header.map(|b| ("a heading band", b.fill)));
    named(parts, shadow, false)
}
