//! Every look's given colours, pinned. The contrast tests pass any colour
//! that holds its ratios, so an accidental change to one would go by them:
//! it fails here. A look changed on purpose changes its line here too.

use super::Look;
use super::palettes::given;
use egui::Color32;

fn hex(c: Color32) -> String {
    format!("{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

/// What `look` is given, in words: whether it is dark, the colours every
/// look starts from, then each one it gives where others work theirs out.
fn described(look: Look) -> String {
    let b = given(look);
    let g = &b.given;
    let mut words = vec![if b.dark { "dark" } else { "light" }.to_string()];
    let base = [
        ("ground", b.ground),
        ("surface", b.surface),
        ("ink", b.ink),
        ("accent", b.route),
        ("added", b.added),
        ("changed", b.changed),
        ("removed", b.removed),
    ];
    words.extend(base.map(|(name, c)| format!("{name} {}", hex(c))));
    let colours = [
        ("control", g.control),
        ("secondary", g.muted),
        ("placeholder", g.faint),
        ("bar", g.bar),
        ("list", g.list),
        ("strip", g.strip),
        ("field", g.field),
        ("selection", g.selection),
        ("outline", g.outline),
        ("border", g.border),
        ("sheet edge", g.sheet_edge),
        ("on fills", g.on_fill),
    ];
    for (name, c) in colours {
        words.extend(c.map(|c| format!("{name} {}", hex(c))));
    }
    let paints = [
        ("title band", g.band),
        ("heading band", g.header),
        ("main button", g.primary),
        ("danger", g.danger),
        ("badge", g.badge),
        ("tag", g.tag),
        ("shown row", g.shown),
        ("ticked row", g.row),
        ("ticked box", g.tick),
    ];
    for (name, paint) in paints {
        words.extend(paint.map(|p| format!("{name} {}/{}", hex(p.fill), hex(p.text))));
    }
    words.join(", ")
}

/// Each look's colours, as `described` gives them.
const PINNED: [(Look, &str); 13] = [
    (
        Look::Dark,
        "dark, ground 161A1F, surface 1F242B, ink E3E8EE, accent 6FA8E6, added 5FC48C, \
         changed E3B256, removed F27C70",
    ),
    (
        Look::Light,
        "light, ground EEF1F4, surface FFFFFF, ink 1C232B, accent 2A63A0, added 1F7446, \
         changed 8C5A0B, removed B23327",
    ),
    (
        Look::HighContrast,
        "dark, ground 000000, surface 000000, ink FFFFFF, accent FFE600, added 7CFF7C, \
         changed FFC400, removed FF9A8F, control 000000, secondary C8C8C8, \
         placeholder 9A9A9A, bar 000000, outline FFFFFF, border FFFFFF, sheet edge FFFFFF",
    ),
    (
        Look::FutureNeon,
        "dark, ground 0A0A16, surface 13132A, ink F0EEFF, accent 2DE2FF, added 4DFFA6, \
         changed FFD84D, removed FF6B8B, bar 15112E",
    ),
    (
        Look::LegalPad,
        "light, ground FBF3A0, surface FFF9C9, ink 14213D, accent 1B46A8, added 1B5E34, \
         changed 7A4300, removed A3211B, bar F5EA8C, outline 2A3A66",
    ),
    (
        Look::Blueprint,
        "dark, ground 103A6E, surface 16477F, ink F4F8FF, accent FFE066, added 9DF5BC, \
         changed FFD08A, removed FFC6C6, secondary D2DCEA, bar 0B2E59",
    ),
    (
        Look::GreenScreen,
        "dark, ground 030B05, surface 07150B, ink 7CFF9B, accent FFC14D, added B6FF6A, \
         changed FFD84D, removed FF8573, secondary 5FC77A, bar 0A1F10",
    ),
    (
        Look::Chalkboard,
        "dark, ground 25382C, surface 2C4234, ink F6F3E9, accent FFE27A, added B5EDAE, \
         changed FFC896, removed FFB0B5, bar 5A3D26",
    ),
    (
        Look::Cartoon,
        "light, ground FFF8EA, surface FFFDF6, ink 15151B, accent 2B2BB8, added 0E5A2B, \
         changed 6B3A00, removed 9A1B1B, bar FFD21F, list 86D0FF, strip BDF3C6, \
         field FFFFFF, selection FFD21F, outline 15151B, border 15151B, \
         sheet edge 15151B, on fills 15151B, title band FFA8CC/15151B, \
         heading band D9CCFF/15151B, main button FF8FBF/15151B, danger FF8A65/15151B, \
         badge D9CCFF/15151B, tag 86E07A/15151B, shown row FFFFFF/15151B, \
         ticked row FFD3E0/15151B, ticked box FFD21F/15151B",
    ),
    (
        Look::Whiteboard,
        "light, ground EBEDF0, surface FFFFFF, ink 23262B, accent 1E50C0, added 17692D, \
         changed A04A00, removed B0261C, bar E2E5E9, list FFFFFF, strip E2E5E9, \
         field FFFFFF",
    ),
    (
        Look::Anime,
        "light, ground EFE9FF, surface FFFFFF, ink 1E1B3A, accent B8235A, added 00695C, \
         changed 934200, removed A31515, bar CFE4FF, list FFF0F6, strip ECE6FF, \
         sheet edge 1E1B3A, title band FFD9EA/1E1B3A",
    ),
    (
        Look::Denim,
        "dark, ground 1A2742, surface 233759, ink F1EEE6, accent 9CC8FF, added 8EE3A6, \
         changed F2B84B, removed FF9C8F, bar 152038, list 1D2D4C, strip 152038, \
         title band 4A3020/F1EEE6, main button F0B04A/1A2540",
    ),
    (
        Look::Nature,
        "light, ground E6EEDD, surface FAF8EF, ink 1F2A1B, accent 1F5C99, added 285E1D, \
         changed 7F4C00, removed A12A2A, secondary 525A4D, bar F2E6CC, list DFE9D3, \
         strip F2E6CC, title band F0E4C8/1F2A1B, main button 2E6B34/F7F4E8, \
         danger A12A2A/F7F4E8, ticked box 2E6B34/F7F4E8",
    ),
];

#[test]
fn every_look_starts_from_the_colours_pinned_for_it() {
    for look in Look::ALL {
        let pinned = PINNED.iter().find(|(l, _)| *l == look);
        let pinned = pinned.map(|(_, words)| *words).unwrap_or("nothing pinned");
        assert_eq!(described(look), pinned, "{look:?}");
    }
}
