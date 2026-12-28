//! WCAG 2 contrast, and the colours a palette works out from the ones it is
//! given so that text and marks reach their contrast by construction, for
//! any palette: a fill moves toward the ink or the accent only as far as
//! the text drawn on it allows, and text moves toward the ink until it
//! reads on every fill it sits on.

use super::palettes::Base;
use super::{Paint, Palette, mix, states};
use egui::Color32;
use egui::epaint::Shadow;

#[path = "contrast_beside.rs"]
mod outside;
pub use outside::{beside, beside_menu, beside_sheet, rounded};

/// Text against what it is drawn on (WCAG 1.4.3, AA).
pub const TEXT: f64 = 4.5;
/// The ink on the ground and surface, the most read of all.
pub const INK: f64 = 7.0;
/// A mark, an outline or a ring against what it lies on (WCAG 1.4.11).
pub const MARK: f64 = 3.0;
/// Secondary text aims a little past `TEXT`, so placeholder text fits
/// under it and above `TEXT`.
const MUTED: f64 = 5.0;
/// How finely a mix is searched: under one step of a channel.
const STEP: f32 = 0.0025;

fn channel(v: u8) -> f64 {
    let v = f64::from(v) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Relative luminance, 0 for black to 1 for white.
pub fn luminance(c: Color32) -> f64 {
    0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}

/// The contrast of two opaque colours, 1 to 21.
pub fn ratio(a: Color32, b: Color32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// `top` as it shows over the opaque `under`: what a translucent colour
/// is to the eye, and so to the contrast rules.
pub fn over(top: Color32, under: Color32) -> Color32 {
    let a = f32::from(top.a()) / 255.0;
    if a <= 0.0 {
        return under;
    }
    // Color32 is premultiplied: its channels already carry the alpha.
    let m = |t: u8, u: u8| (f32::from(t) + f32::from(u) * (1.0 - a)).round().min(255.0) as u8;
    Color32::from_rgb(
        m(top.r(), under.r()),
        m(top.g(), under.g()),
        m(top.b(), under.b()),
    )
}

/// `from` moved toward `to`, from `least` on, by as little as makes it
/// reach `need` against every colour of `against`; `to` if nothing short
/// of it does.
pub fn toward(from: Color32, to: Color32, least: f32, need: f64, against: &[Color32]) -> Color32 {
    let mut t = least;
    while t < 1.0 {
        let c = mix(from, to, t);
        if against.iter().all(|g| ratio(c, *g) >= need) {
            return c;
        }
        t += STEP;
    }
    to
}

/// `base` moved toward `to` by `most`, or by less where one of `texts`
/// drawn on it would fall under `TEXT`.
pub fn fill(base: Color32, to: Color32, most: f32, texts: &[Color32]) -> Color32 {
    let mut t = most;
    while t > 0.0 {
        let c = mix(base, to, t);
        if texts.iter().all(|x| ratio(*x, c) >= TEXT) {
            return c;
        }
        t -= STEP;
    }
    base
}

/// Everything a palette works out from `b`, whose sheets and menus cast
/// `shadows` (`visuals::shadows`), and whose drawing puts `drawn` at its
/// strongest behind text and controls (`decor::strongest`): an outline, a
/// sheet's edge and a menu's are seen against the drawing as well, at
/// either extreme the renderer may round it to (`rounded`).
pub fn work_out(b: &Base, [sheet, menu]: &[Shadow; 2], drawn: &[Color32]) -> Palette {
    let g = &b.given;
    let status = [b.route, b.added, b.changed, b.removed];
    let control = g
        .control
        .unwrap_or_else(|| fill(b.surface, b.ink, if b.dark { 0.07 } else { 0.05 }, &status));
    let list = g.list.unwrap_or(b.ground);
    let strip = g.strip.unwrap_or(b.ground);
    // Fills a theme gives outright: text has to read on them as given.
    let given: Vec<Color32> = [g.bar, g.list, g.strip]
        .into_iter()
        .flatten()
        .chain(g.band.iter().chain(&g.header).map(|p| p.fill))
        .collect();
    let mut plain = vec![b.ground, b.surface, control];
    plain.extend(&given);
    let muted = g
        .muted
        .unwrap_or_else(|| toward(b.surface, b.ink, 0.62, MUTED, &plain));
    let mut texts = status.to_vec();
    texts.extend([muted, b.ink]);
    let bar = g
        .bar
        .unwrap_or_else(|| fill(b.ground, b.route, if b.dark { 0.14 } else { 0.12 }, &texts));
    let tint = fill(b.surface, b.route, 0.18, &texts);
    let on_fill = g
        .on_fill
        .unwrap_or(if b.dark { b.ground } else { Color32::WHITE });
    let mut around = plain.clone();
    around.extend([bar, list, strip]);
    around.extend(drawn.iter().flat_map(|c| rounded(*c)));
    let outline = g
        .outline
        .unwrap_or_else(|| toward(b.surface, b.ink, 0.14, MARK, &around));
    let [hover, press, open] = states::control(control, b.ink, 0.14, &texts);
    let [clear_hover, clear_press] = states::row(list, b.ink, 26.0 / 255.0, &texts);
    let row = g.row.unwrap_or(Paint {
        fill: tint,
        text: b.ink,
    });
    // The window behind an open sheet, dimmed (`dialogs::sheet`).
    let dim = Color32::from_black_alpha(if b.dark { 150 } else { 90 });
    let mut p = Palette {
        ground: b.ground,
        surface: b.surface,
        ink: b.ink,
        route: b.route,
        added: b.added,
        changed: b.changed,
        removed: b.removed,
        dark: b.dark,
        list,
        strip,
        field: g.field.unwrap_or(b.ground),
        primary: g.primary.unwrap_or(Paint {
            fill: b.route,
            text: on_fill,
        }),
        danger: g.danger.unwrap_or(Paint {
            fill: b.removed,
            text: on_fill,
        }),
        badge: g.badge.unwrap_or(Paint {
            fill: tint,
            text: b.route,
        }),
        tag: g.tag.or(g.badge).unwrap_or(Paint {
            fill: tint,
            text: b.route,
        }),
        shown: g.shown.unwrap_or(row),
        row,
        tick: g.tick.unwrap_or(Paint {
            fill: b.route,
            text: on_fill,
        }),
        band: g.band,
        header: g.header,
        muted,
        faint: g.faint.unwrap_or_else(|| {
            toward(
                b.ground,
                b.ink,
                if b.dark { 0.34 } else { 0.40 },
                TEXT,
                &[b.ground, b.surface, g.field.unwrap_or(b.ground)],
            )
        }),
        border: g
            .border
            .unwrap_or_else(|| mix(b.surface, b.ink, if b.dark { 0.14 } else { 0.16 })),
        outline,
        control,
        hover,
        press,
        open,
        bar,
        selection: g
            .selection
            .unwrap_or_else(|| fill(b.surface, b.route, 0.35, &[b.ink])),
        clear_hover,
        clear_press,
        // Worked out below, against the rest.
        sheet_edge: b.ink,
        menu_edge: b.ink,
        dim,
        // The viewer's band behind a changed line, and the gap facing a
        // line only the other copy has: the sign beside each says which.
        band_changed: fill(b.surface, b.changed, 0.22, &[b.ink, muted]),
        part_changed: fill(b.surface, b.changed, 0.45, &[b.ink]),
        gap: fill(b.surface, b.ink, 0.06, &[b.ink, muted]),
        here: b.ink,
        there: b.ink,
    };
    // Text like any other, so each reads on every fill text is drawn on.
    let mut under = plain.clone();
    under.extend([hover, press, open, bar, list, strip]);
    under.extend([clear_hover, clear_press, p.field, p.row.fill, p.shown.fill]);
    // Each with another for the looks whose links or buttons have its hue.
    let [violet, cyan] = match b.dark {
        true => [[0xB9A5FF, 0xF0A3E0], [0x5CD3E6, 0x8FB8FF]],
        false => [[0x6A3FC4, 0xA0288C], [0x00697F, 0x1C5BB8]],
    };
    let apart = |hue: u32| {
        let hue = super::hex(hue);
        let from = |c: Color32| {
            let by = |i: usize| i32::from(hue[i]).abs_diff(i32::from(c[i]));
            by(0) + by(1) + by(2)
        };
        from(p.route).min(from(p.primary.fill))
    };
    let of = |[usual, other]: [u32; 2]| match apart(usual) < 60 && apart(other) > apart(usual) {
        true => other,
        false => usual,
    };
    let (violet, cyan) = (of(violet), of(cyan));
    p.here = toward(super::hex(violet), b.ink, 0.0, TEXT, &under);
    p.there = toward(super::hex(cyan), b.ink, 0.0, TEXT, &under);
    // A sheet's edge lies over the window dimmed, the drawing too; a
    // menu's over it as it is.
    let edge = |beside: Vec<(String, Color32)>, shadow: &Shadow, dim: Color32| {
        let mut against: Vec<Color32> = beside.into_iter().map(|(_, c)| c).collect();
        against.extend(
            drawn
                .iter()
                .flat_map(|c| self::beside(shadow, over(dim, *c)))
                .flat_map(rounded),
        );
        toward(b.surface, b.ink, 0.14, MARK, &against)
    };
    let clear = Color32::TRANSPARENT;
    p.sheet_edge = g
        .sheet_edge
        .unwrap_or_else(|| edge(beside_sheet(&p, sheet), sheet, p.dim));
    p.menu_edge = g
        .sheet_edge
        .unwrap_or_else(|| edge(beside_menu(&p, menu), menu, clear));
    p
}

#[cfg(test)]
#[path = "contrast_tests.rs"]
mod tests;
