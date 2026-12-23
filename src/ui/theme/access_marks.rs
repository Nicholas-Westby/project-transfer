//! Rule 2 of the contrast rules, what has to be seen at 3:1 against what
//! it lies on, and every row of finding 16 of the accessibility audit.

use super::super::contrast::{MARK, TEXT, beside, beside_menu, beside_sheet, over, rounded};
use super::super::{Look, Palette, visuals};
use super::{Pair, pair, states};
use egui::Color32;

/// A sheet's edge and a menu's or a tooltip's outline against what lies
/// just outside each, under the shadow or glow it casts, in the colours
/// and shadows egui draws them with. Finding 16's row for the sheet's edge
/// is all of the sheet's.
pub(super) fn edges(look: Look, p: &Palette, v: &mut Vec<Pair>) {
    let style = visuals::style(look, 1.0);
    let drawn = &style.visuals;
    for (beside, bg) in beside_sheet(p, &drawn.window_shadow) {
        let edge = p.sheet_edge;
        pair(v, format!("a sheet's edge beside {beside}"), edge, bg, MARK);
        pair(v, "16: a sheet's edge on the dimmed window", edge, bg, MARK);
    }
    let outline = drawn.window_stroke.color;
    for (beside, bg) in beside_menu(p, &drawn.popup_shadow) {
        let what = format!("a menu's or a tooltip's outline beside {beside}");
        pair(v, what, outline, bg, MARK);
    }
}

/// A sheet's edge and a menu's or a tooltip's outline beside each colour
/// `look` declares for its drawing (`drawn`), as `edges` holds them beside
/// the plain fills: dimmed behind a sheet, and under the most of the
/// shadow or glow each casts.
pub(super) fn edges_beside(look: Look, p: &Palette, drawn: &[(&str, Color32)], v: &mut Vec<Pair>) {
    let style = visuals::style(look, 1.0);
    let shadows = &style.visuals;
    let outline = shadows.window_stroke.color;
    // Each a blend, at either extreme it may be drawn as.
    for &(place, c) in drawn {
        let dimmed = beside(&shadows.window_shadow, over(p.dim, c));
        for bg in dimmed.into_iter().flat_map(rounded) {
            let what = format!("a sheet's edge beside the dimmed drawing: {place}");
            pair(v, what, p.sheet_edge, bg, MARK);
        }
        for bg in beside(&shadows.popup_shadow, c)
            .into_iter()
            .flat_map(rounded)
        {
            let what = format!("a menu's outline beside the drawing: {place}");
            pair(v, what, outline, bg, MARK);
        }
    }
}

/// Rule 2: what has to be seen, 3:1.
pub(super) fn marks(p: &Palette, v: &mut Vec<Pair>) {
    let mut around = vec![
        ("the ground", p.ground),
        ("the surface", p.surface),
        ("a control's fill", p.control),
        ("the session bar", p.bar()),
        ("the project list", p.list),
        ("the activity strip", p.strip),
        ("a field", p.field),
    ];
    // A control can sit on a band, and a ring round one lies on it.
    around.extend(p.band.map(|b| ("a sheet's title band", b.fill)));
    around.extend(p.header.map(|b| ("a section heading's band", b.fill)));
    for (fill, bg) in around {
        pair(
            v,
            format!("a control's outline on {fill}"),
            p.outline,
            bg,
            MARK,
        );
        pair(v, format!("the focus ring on {fill}"), p.route, bg, MARK);
    }
    pair(v, "the ring on the shown row", p.route, p.shown.fill, MARK);
    pair(
        v,
        "the outline of the chosen choice",
        p.route,
        p.selection,
        MARK,
    );
    pair(v, "the shown row's bar", p.route, p.shown.fill, MARK);
    pair(v, "the text cursor", p.route, p.field, MARK);
    pair(
        v,
        "the check on the chosen theme",
        p.on(p.route),
        p.route,
        MARK,
    );
    pair(
        v,
        "a scroll bar's handle on its track",
        p.outline,
        p.ground,
        MARK,
    );
    pair(
        v,
        "a mark where two copies of a file differ",
        p.changed,
        p.ground,
        MARK,
    );
    for (what, fill) in [
        ("a ticked box", p.tick.fill),
        ("a ticked added line", p.added),
        ("a ticked changed line", p.changed),
        ("a ticked removed line", p.removed),
    ] {
        pair(v, format!("the check in {what}"), p.on(fill), fill, MARK);
    }
    for (status, c) in [("added", p.added), ("removed", p.removed)] {
        for (fill, bg) in [("the session bar", p.bar()), ("the surface", p.surface)] {
            pair(v, format!("an {status} dot on {fill}"), c, bg, MARK);
        }
    }
}

/// Every row of both tables of finding 16 of the accessibility audit.
pub(super) fn finding_16(p: &Palette, v: &mut Vec<Pair>) {
    let link_fills = [("pointed at", p.hover), ("pressed or focused", p.press)];
    for (state, bg) in link_fills {
        pair(v, format!("16: a grey link {state}"), p.muted(), bg, TEXT);
        pair(v, format!("16: an accent link {state}"), p.route, bg, TEXT);
        pair(v, format!("16: a red link {state}"), p.removed, bg, TEXT);
    }
    let rows = [("pointed at", p.clear_hover), ("focused", p.clear_press)];
    for (state, bg) in rows {
        pair(
            v,
            format!("16: a list row's name {state}"),
            p.muted(),
            bg,
            TEXT,
        );
    }
    for (name, paint) in [
        ("the shown row", p.shown),
        ("a Route button", p.primary),
        ("a red button", p.danger),
    ] {
        for (state, bg) in states(paint).into_iter().skip(1) {
            pair(
                v,
                format!("16: text on {name} {state}"),
                paint.text,
                bg,
                TEXT,
            );
            // Its focus ring is drawn in its text's colour.
            pair(
                v,
                format!("16: the ring of {name} {state}"),
                paint.text,
                bg,
                MARK,
            );
        }
    }
    pair(v, "16: a badge's text", p.badge.text, p.badge.fill, TEXT);
    pair(v, "16: the More button's dots", p.muted(), p.hover, MARK);
    pair(v, "16: text on a changed line", p.ink, p.band_changed, TEXT);
    pair(
        v,
        "16: a changed line's number",
        p.muted(),
        p.band_changed,
        TEXT,
    );
    let part = "16: text on what differs in a line";
    pair(v, part, p.ink, p.part_changed, TEXT);
    // The line under what differs, and the one round the difference that
    // is counted, which can lie on any of them.
    for (what, bg) in [
        ("what differs", p.part_changed),
        ("a changed line", p.band_changed),
        ("a gap", p.gap),
    ] {
        pair(v, format!("16: a line on {what}"), p.changed, bg, MARK);
    }
    pair(v, "16: Ignore… on a pointed line", p.route, p.control, TEXT);
    pair(v, "16: a skipped file's mark", p.removed, p.surface, MARK);
    pair(v, "16: the update dot on the bar", p.route, p.bar(), MARK);
    pair(
        v,
        "16: a progress bar on its track",
        p.route,
        p.ground,
        MARK,
    );
    pair(
        v,
        "16: a progress bar on the sheet",
        p.route,
        p.surface,
        MARK,
    );
    let palette_pairs = [
        ("grey text on the list", p.muted(), p.list),
        ("grey text on the bar", p.muted(), p.bar()),
        ("a grey mark on the shown row", p.muted(), p.shown.fill),
        ("changed on the ground", p.changed, p.ground),
        ("changed on the strip", p.changed, p.strip),
        ("changed on the shown row", p.changed, p.shown.fill),
        ("changed on the surface", p.changed, p.surface),
        ("added on the ground", p.added, p.ground),
        ("added on the strip", p.added, p.strip),
        ("added on the surface", p.added, p.surface),
        ("placeholder on a field", p.faint(), p.field),
    ];
    for (what, fg, bg) in palette_pairs {
        pair(v, format!("16: {what}"), fg, bg, TEXT);
    }
}
