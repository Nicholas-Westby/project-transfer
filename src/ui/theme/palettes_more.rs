//! The colours given to the looks added last: Whiteboard, Anime, Denim
//! and Nature (`palettes::given`), kept apart for the length of
//! `palettes.rs`. As there, everything else is worked out.

use super::super::{Paint, hex};
use super::{Base, Given, base, with};
use egui::Color32;

/// White boards on a pale grey wall, written on in marker: black for
/// text, blue for the accent, green, orange and red for what changed. The
/// project list is a board as the project view is; the session bar and
/// the activity strip are aluminium rails.
pub fn whiteboard() -> Base {
    let rail = Some(hex(0xE2E5E9));
    let board = Some(Color32::WHITE);
    with(
        base(
            false, 0xEBEDF0, 0xFFFFFF, 0x23262B, 0x1E50C0, 0x17692D, 0xA04A00, 0xB0261C,
        ),
        Given {
            bar: rail,
            strip: rail,
            list: board,
            field: board,
            ..Given::default()
        },
    )
}

/// Pastel cels in a deep indigo line: a sky-blue bar, a sakura-pink list,
/// a lavender strip, a pink band behind a sheet's title, and sheets and
/// menus edged in the ink.
pub fn anime() -> Base {
    let ink = hex(0x1E1B3A);
    with(
        base(
            false, 0xEFE9FF, 0xFFFFFF, 0x1E1B3A, 0xB8235A, 0x00695C, 0x934200, 0xA31515,
        ),
        Given {
            bar: Some(hex(0xCFE4FF)),
            list: Some(hex(0xFFF0F6)),
            strip: Some(hex(0xECE6FF)),
            band: Some(Paint {
                fill: hex(0xFFD9EA),
                text: ink,
            }),
            sheet_edge: Some(ink),
            ..Given::default()
        },
    )
}

/// Indigo cloth in off-white thread, darker at the waistband (the bar)
/// and the hem (the strip); a brass main button, and a leather patch
/// behind a sheet's title.
pub fn denim() -> Base {
    let ink = hex(0xF1EEE6);
    let hem = Some(hex(0x152038));
    with(
        base(
            true, 0x1A2742, 0x233759, 0xF1EEE6, 0x9CC8FF, 0x8EE3A6, 0xF2B84B, 0xFF9C8F,
        ),
        Given {
            bar: hem,
            strip: hem,
            list: Some(hex(0x1D2D4C)),
            band: Some(Paint {
                fill: hex(0x4A3020),
                text: ink,
            }),
            primary: Some(Paint {
                fill: hex(0xF0B04A),
                text: hex(0x1A2540),
            }),
            ..Given::default()
        },
    )
}

/// Pale sage and cream paper under forest-dark ink, a lake-blue accent,
/// light wood for the bar, the strip and a sheet's title band, and forest
/// green buttons with cream text.
pub fn nature() -> Base {
    let cream = hex(0xF7F4E8);
    let wood = Some(hex(0xF2E6CC));
    let on = |fill: u32| {
        Some(Paint {
            fill: hex(fill),
            text: cream,
        })
    };
    with(
        base(
            false, 0xE6EEDD, 0xFAF8EF, 0x1F2A1B, 0x1F5C99, 0x285E1D, 0x7F4C00, 0xA12A2A,
        ),
        Given {
            bar: wood,
            strip: wood,
            list: Some(hex(0xDFE9D3)),
            // Secondary text set darker than worked out, so it keeps 4.5:1
            // over the ferns and the grain.
            muted: Some(hex(0x525A4D)),
            // Pale enough that every text colour keeps 4.5:1 on it with
            // the grain over it.
            band: Some(Paint {
                fill: hex(0xF0E4C8),
                text: hex(0x1F2A1B),
            }),
            primary: on(0x2E6B34),
            danger: on(0xA12A2A),
            tick: on(0x2E6B34),
            ..Given::default()
        },
    )
}
