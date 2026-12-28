//! Every look, the old ones included, holds to one set of contrast rules,
//! pair by pair: text 4.5:1 on every fill it is drawn on (the ink 7:1 on
//! the ground and the surface), marks and outlines 3:1, and secondary text
//! between the ink and placeholder text. A look that fails can't be added.

use super::contrast::{INK, MARK, TEXT, ratio, rounded};
use super::{Look, Paint, Palette};
use egui::Color32;

#[path = "access_marks.rs"]
mod marks;

pub struct Pair {
    pub what: String,
    pub fg: Color32,
    pub bg: Color32,
    pub need: f64,
}

impl Pair {
    pub fn ratio(&self) -> f64 {
        ratio(self.fg, self.bg)
    }
}

fn pair(v: &mut Vec<Pair>, what: impl Into<String>, fg: Color32, bg: Color32, need: f64) {
    v.push(Pair {
        what: what.into(),
        fg,
        bg,
        need,
    });
}

/// The colours text is drawn in, everywhere but in an empty field.
fn texts(p: &Palette) -> [(&'static str, Color32); 8] {
    [
        ("ink", p.ink),
        ("secondary text", p.muted()),
        ("the accent", p.route),
        ("added", p.added),
        ("changed", p.changed),
        ("removed", p.removed),
        ("this computer", p.here),
        ("the other computer", p.there),
    ]
}

/// The fills any text may be drawn on.
fn fills(p: &Palette) -> Vec<(&'static str, Color32)> {
    let mut v = vec![
        ("the ground", p.ground),
        ("the surface", p.surface),
        ("a control at rest", p.control),
        ("a control under the pointer, or a link's backdrop", p.hover),
        ("a control pressed or focused", p.press),
        ("an open control", p.open),
        ("the session bar", p.bar()),
        ("the project list", p.list),
        ("the activity strip", p.strip),
        ("the shown project's row", p.shown.fill),
        ("a row ticked to transfer", p.row.fill),
        ("a list row under the pointer", p.clear_hover),
        ("a list row pressed or focused", p.clear_press),
        ("a field or command output", p.field),
    ];
    if let Some(band) = p.band {
        v.push(("a sheet's title band", band.fill));
    }
    if let Some(header) = p.header {
        v.push(("a section heading's band", header.fill));
    }
    v
}

/// What fills `paint` takes: at rest, under the pointer, pressed.
fn states(paint: Paint) -> [(&'static str, Color32); 3] {
    let [hover, press] = super::states::of(paint);
    [
        ("at rest", paint.fill),
        ("under the pointer", hover),
        ("pressed or focused", press),
    ]
}

/// Every pair `look` is held to.
pub fn pairs(look: Look) -> Vec<Pair> {
    let p = Palette::look(look);
    let mut v = Vec::new();
    for (fill, bg) in fills(p) {
        for (text, fg) in texts(p) {
            pair(&mut v, format!("{text} on {fill}"), fg, bg, TEXT);
        }
    }
    for (fill, bg) in [("the ground", p.ground), ("the surface", p.surface)] {
        pair(&mut v, format!("ink on {fill}"), p.ink, bg, INK);
    }
    for (fill, bg) in [
        ("the ground", p.ground),
        ("the surface", p.surface),
        ("a field", p.field),
    ] {
        pair(
            &mut v,
            format!("placeholder on {fill}"),
            p.faint(),
            bg,
            TEXT,
        );
    }
    pair(&mut v, "chosen or selected text", p.ink, p.selection, TEXT);
    for (name, paint) in [
        ("the main button", p.primary),
        ("a button that removes", p.danger),
        ("a badge", p.badge),
        ("a tag", p.tag),
        ("the shown project's row", p.shown),
        ("a row ticked to transfer", p.row),
        ("a ticked box", p.tick),
    ] {
        for (state, bg) in states(paint) {
            pair(
                &mut v,
                format!("text on {name} {state}"),
                paint.text,
                bg,
                TEXT,
            );
        }
    }
    for (what, paint) in [("title", p.band), ("heading", p.header)] {
        if let Some(paint) = paint {
            pair(
                &mut v,
                format!("a {what} on its band"),
                paint.text,
                paint.fill,
                TEXT,
            );
        }
    }
    marks::marks(p, &mut v);
    marks::edges(look, p, &mut v);
    marks::finding_16(p, &mut v);
    drawing(look, p, &mut v);
    v
}

/// Rule 4: what a look draws lowers none of the rest. Against the
/// strongest colour the drawing puts behind or beside text and controls,
/// as the look declares it and at either extreme the renderer may round
/// that blend to, every text colour holds 4.5:1 and what has to be seen
/// 3:1: a control's outline and the focus ring on it, and a sheet's edge
/// and a menu's outline beside it.
fn drawing(look: Look, p: &Palette, v: &mut Vec<Pair>) {
    let drawn = super::decor::strongest(look);
    for &(place, c) in &drawn {
        for bg in rounded(c) {
            for (text, fg) in texts(p) {
                pair(v, format!("{text} on the drawing: {place}"), fg, bg, TEXT);
            }
            let outline = format!("a control's outline on the drawing: {place}");
            pair(v, outline, p.outline, bg, MARK);
            let ring = format!("the focus ring on the drawing: {place}");
            pair(v, ring, p.route, bg, MARK);
        }
    }
    marks::edges_beside(look, p, &drawn, v);
}

/// Rule 6: on every fill placeholder text can be on, the ink stands out
/// most, then secondary text, then placeholder text.
fn hierarchy(p: &Palette) -> Vec<String> {
    let mut bad = Vec::new();
    for (fill, bg) in [
        ("the ground", p.ground),
        ("the surface", p.surface),
        ("a field", p.field),
    ] {
        let (ink, muted, faint) = (ratio(p.ink, bg), ratio(p.muted(), bg), ratio(p.faint(), bg));
        if !(ink > muted && muted > faint) {
            bad.push(format!(
                "on {fill}: ink {ink:.2}, secondary {muted:.2}, placeholder {faint:.2}"
            ));
        }
    }
    bad
}

#[test]
fn every_look_passes_every_pair() {
    let mut bad = Vec::new();
    for look in Look::ALL {
        for p in pairs(look) {
            if p.ratio() < p.need {
                bad.push(format!(
                    "{look:?}: {} is {:.2}, needs {} ({:?} on {:?})",
                    p.what,
                    p.ratio(),
                    p.need,
                    p.fg,
                    p.bg
                ));
            }
        }
        let p = Palette::look(look);
        bad.extend(hierarchy(p).into_iter().map(|b| format!("{look:?}: {b}")));
    }
    assert!(
        bad.is_empty(),
        "{} failures:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// By as much as the band stands out from the lines around it, or nobody
/// would find it there.
#[test]
fn what_differs_in_a_line_stands_out_from_its_band() {
    for look in Look::ALL {
        let p = Palette::look(look);
        let band = ratio(p.band_changed, p.surface);
        let part = ratio(p.part_changed, p.band_changed);
        assert!(band >= 1.3 && part >= 1.3, "{look:?}: {band:.2} {part:.2}");
    }
}

/// The lowest contrast each look reaches for text, the ink and marks, as
/// the report gives them. Run with `--nocapture` to see them.
#[test]
fn the_lowest_contrast_of_each_look() {
    for look in Look::ALL {
        let all = pairs(look);
        let low = |keep: &dyn Fn(&Pair) -> bool| {
            all.iter()
                .filter(|p| keep(p))
                .min_by(|a, b| a.ratio().total_cmp(&b.ratio()))
                .map(|p| format!("{:.2} ({})", p.ratio(), p.what))
                .unwrap_or_default()
        };
        let ink = Palette::look(look).ink;
        println!(
            "{look:?}: text {} | ink {} | marks {}",
            low(&|p| p.need == TEXT),
            low(&|p| p.need >= TEXT && p.fg == ink),
            low(&|p| p.need == MARK)
        );
    }
}

/// Each row of finding 16 as it measures now, in Dark and in Light and at
/// its lowest in any look, for the report on it. Run with `--nocapture`.
#[test]
fn finding_16_as_it_measures_now() {
    use std::collections::BTreeMap;
    let lowest = |looks: &[Look]| {
        let mut low: BTreeMap<String, f64> = BTreeMap::new();
        for look in looks {
            for p in pairs(*look)
                .into_iter()
                .filter(|p| p.what.starts_with("16: "))
            {
                let r = p.ratio();
                low.entry(p.what).and_modify(|l| *l = l.min(r)).or_insert(r);
            }
        }
        low
    };
    let (dark, light, all) = (
        lowest(&[Look::Dark]),
        lowest(&[Look::Light]),
        lowest(&Look::ALL),
    );
    for (what, low) in all {
        println!(
            "{what}: Dark {:.2}, Light {:.2}, lowest of all looks {low:.2}",
            dark.get(&what).copied().unwrap_or(f64::NAN),
            light.get(&what).copied().unwrap_or(f64::NAN),
        );
    }
}
