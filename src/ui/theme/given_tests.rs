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
const PINNED: [(Look, &str); Look::ALL.len()] = [
    (
        Look::Dark,
        "dark, ground 101621, surface 1A2332, ink F1F5FC, accent 8FBAFF, added 61DFAB, \
         changed FFCB75, removed FF938F, control 263449, secondary B3C1D8, bar 202E45, \
         strip 151E2D",
    ),
    (
        Look::Light,
        "light, ground EDF2FA, surface FFFFFF, ink 182539, accent 2054B4, added 11724D, \
         changed 864B05, removed B3283F, control F0F5FF, secondary 4D5F78, bar DEE9FB, \
         strip E4ECF8, field F6F9FF",
    ),
    (
        Look::HighContrast,
        "dark, ground 000000, surface 000000, ink FFFFFF, accent FFE600, added 74FFBE, \
         changed FFBC64, removed FF9BAE, control 000000, secondary D6DCE8, \
         placeholder 9A9A9A, bar 000000, outline FFFFFF, border FFFFFF, sheet edge FFFFFF",
    ),
    (
        Look::FutureNeon,
        "dark, ground 09091D, surface 14112F, ink F5F2FF, accent 2DE2FF, added 57FFC5, \
         changed FFDC75, removed FF91AC, control 272047, secondary C1B9EE, bar 191134",
    ),
    (
        Look::LegalPad,
        "light, ground FAECAF, surface FFFADE, ink 222D4A, accent 2148A2, added 23603D, \
         changed 78420E, removed AA2637, control FFF5C9, bar F9E497, field FFFEED, \
         outline 495677",
    ),
    (
        Look::Blueprint,
        "dark, ground 0B3057, surface 103F70, ink F6FCFF, accent FFE586, added 90F4DB, \
         changed FFD2A3, removed FFB7C2, control 174773, secondary C1DEF6, bar 092645",
    ),
    (
        Look::GreenScreen,
        "dark, ground 020D0B, surface 061E15, ink 9AFFBC, accent FFCD71, added C0FF86, \
         changed FFE578, removed FF9C88, control 103223, secondary 74DDA0, bar 092419",
    ),
    (
        Look::Chalkboard,
        "dark, ground 132C29, surface 203E37, ink FAF8EC, accent FFE394, added A4EDC2, \
         changed FFCE98, removed FFACB4, control 294B42, secondary C2D5C8, bar 19332F",
    ),
    (
        Look::Cartoon,
        "light, ground FFF4DE, surface FFFCF4, ink 191729, accent 3328AB, added 0E5A42, \
         changed 763A0D, removed 991D41, control FFF7E4, bar FFD64D, list 98DAFF, \
         strip AFF0D5, field FFFFFF, selection FFD64D, outline 191729, border 191729, \
         sheet edge 191729, on fills 191729, title band FFB4D0/191729, \
         heading band D9CCFF/191729, main button FF93B5/191729, danger FF8A65/191729, \
         badge D9CCFF/191729, tag 86E07A/191729, shown row FFFFFF/191729, \
         ticked row FFD3E0/191729, ticked box FFD64D/191729",
    ),
    (
        Look::Whiteboard,
        "light, ground EDF0FA, surface FFFFFF, ink 1D2443, accent 4937B6, added 00634F, \
         changed 894000, removed AB2545, control F3F3FF, bar E4E6FF, list F0FBF9, \
         strip F8FAFF, field FFFFFF, shown row DCD9FF/282067",
    ),
    (
        Look::Anime,
        "light, ground E8E4FF, surface FFFCFF, ink 241C46, accent A61858, added 005F59, \
         changed 883C07, removed 9C162D, control F6EEFF, bar C6E5FF, list FFEAF4, \
         strip E6DFFF, field FFFAFF, sheet edge 241C46, title band FFD3E8/241C46",
    ),
    (
        Look::Denim,
        "dark, ground 101E34, surface 213858, ink FFF8E9, accent ACD6FF, added 9FE4C6, \
         changed FFCE81, removed FFACA0, control 2E4666, secondary C1D0E1, bar 152740, \
         list 192C49, strip 152740, title band 583320/FFF8E9, main button FDC16B/282038",
    ),
    (
        Look::Nature,
        "light, ground E3EEDC, surface FCFBF2, ink 142F27, accent 105C73, added 225C32, \
         changed 79420B, removed 9D2E31, control EFF4DF, secondary 405A4F, bar F6EBD2, \
         list DFECD6, strip F6EBD2, field F3F6E7, title band F6E8CB/142F27, \
         main button 216246/F7F4E8, danger 9D2E31/F7F4E8, ticked box 216246/F7F4E8",
    ),
    (
        Look::Bubbles,
        "dark, ground 090F27, surface 101B36, ink F2FAFF, accent 82E9FF, added 88F5CE, \
         changed FFDA96, removed FFADCA, control 22365B, secondary BED4F5, bar 132142, \
         strip 101833, main button 8FE8F4/09233D, shown row 323365/F6F3FF",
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
