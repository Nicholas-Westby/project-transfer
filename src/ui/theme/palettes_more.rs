//! The remaining base colours for `palettes::given`.

use super::super::{Paint, hex};
use super::{Base, Given, base, with};
use egui::Color32;

/// White boards on a pale grey wall, written on in marker: black for
/// text, blue for the accent, green, orange and red for what changed. The
/// project list is a board as the project view is; the session bar and
/// the activity strip are aluminium rails.
pub fn whiteboard() -> Base {
    let rail = Some(hex(0xE1E8F0));
    let board = Some(Color32::WHITE);
    with(
        base(
            false, 0xD6DFEA, 0xFFFFFF, 0x18273B, 0x154AAC, 0x0A603C, 0x8C4000, 0xAE2539,
        ),
        Given {
            bar: rail,
            strip: rail,
            list: board,
            field: board,
            control: Some(hex(0xEFF6FC)),
            ..Given::default()
        },
    )
}

/// Pastel cels in a deep indigo line: a sky-blue bar, a sakura-pink list,
/// a lavender strip, a pink band behind a sheet's title, and sheets and
/// menus edged in the ink.
pub fn anime() -> Base {
    let ink = hex(0x241C46);
    with(
        base(
            false, 0xE8E4FF, 0xFFFCFF, 0x241C46, 0xA61858, 0x005F59, 0x883C07, 0x9C162D,
        ),
        Given {
            bar: Some(hex(0xC6E5FF)),
            list: Some(hex(0xFFEAF4)),
            strip: Some(hex(0xE6DFFF)),
            field: Some(hex(0xFFFAFF)),
            control: Some(hex(0xF6EEFF)),
            band: Some(Paint {
                fill: hex(0xFFD3E8),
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
    let ink = hex(0xFFF8E9);
    let hem = Some(hex(0x152740));
    with(
        base(
            true, 0x101E34, 0x213858, 0xFFF8E9, 0xACD6FF, 0x9FE4C6, 0xFFCE81, 0xFFACA0,
        ),
        Given {
            bar: hem,
            strip: hem,
            list: Some(hex(0x192C49)),
            control: Some(hex(0x2E4666)),
            muted: Some(hex(0xC1D0E1)),
            band: Some(Paint {
                fill: hex(0x583320),
                text: ink,
            }),
            primary: Some(Paint {
                fill: hex(0xFDC16B),
                text: hex(0x282038),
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
    let wood = Some(hex(0xF6EBD2));
    let on = |fill: u32| {
        Some(Paint {
            fill: hex(fill),
            text: cream,
        })
    };
    with(
        base(
            false, 0xE3EEDC, 0xFCFBF2, 0x142F27, 0x105C73, 0x225C32, 0x79420B, 0x9D2E31,
        ),
        Given {
            bar: wood,
            strip: wood,
            list: Some(hex(0xDFECD6)),
            // Secondary text set darker than worked out, so it keeps 4.5:1
            // over the ferns and the grain.
            muted: Some(hex(0x405A4F)),
            // Pale enough that every text colour keeps 4.5:1 on it with
            // the grain over it.
            band: Some(Paint {
                fill: hex(0xF6E8CB),
                text: hex(0x142F27),
            }),
            primary: on(0x216246),
            danger: on(0x9D2E31),
            tick: on(0x216246),
            control: Some(hex(0xEFF4DF)),
            field: Some(hex(0xF3F6E7)),
            ..Given::default()
        },
    )
}

/// Sea glass over a deep blue ground. Pale text leaves room for the
/// reflected light at the edges of the bubbles.
pub fn bubbles() -> Base {
    with(
        base(
            true, 0x090F27, 0x101B36, 0xF2FAFF, 0x82E9FF, 0x88F5CE, 0xFFDA96, 0xFFADCA,
        ),
        Given {
            bar: Some(hex(0x132142)),
            strip: Some(hex(0x101833)),
            control: Some(hex(0x22365B)),
            muted: Some(hex(0xBED4F5)),
            shown: Some(Paint {
                fill: hex(0x323365),
                text: hex(0xF6F3FF),
            }),
            primary: Some(Paint {
                fill: hex(0x8FE8F4),
                text: hex(0x09233D),
            }),
            ..Given::default()
        },
    )
}
