//! The colours each look is given. Everything else in its palette is
//! worked out (`contrast::work_out`), once, the first time it is asked for.

use super::{Look, Paint, Palette, contrast, hex};
use egui::Color32;
use std::sync::OnceLock;

#[path = "palettes_more.rs"]
mod more;

/// What a look is given.
pub struct Base {
    pub ground: Color32,
    pub surface: Color32,
    pub ink: Color32,
    pub route: Color32,
    pub added: Color32,
    pub changed: Color32,
    pub removed: Color32,
    pub dark: bool,
    pub given: Given,
}

/// Colours a look sets itself where the others work theirs out.
#[derive(Default)]
pub struct Given {
    /// A control's fill at rest, and secondary and placeholder text.
    pub control: Option<Color32>,
    pub muted: Option<Color32>,
    pub faint: Option<Color32>,
    pub bar: Option<Color32>,
    pub list: Option<Color32>,
    pub strip: Option<Color32>,
    pub field: Option<Color32>,
    pub band: Option<Paint>,
    pub header: Option<Paint>,
    pub primary: Option<Paint>,
    pub danger: Option<Paint>,
    pub badge: Option<Paint>,
    pub tag: Option<Paint>,
    pub shown: Option<Paint>,
    pub row: Option<Paint>,
    pub tick: Option<Paint>,
    pub selection: Option<Color32>,
    pub outline: Option<Color32>,
    pub border: Option<Color32>,
    pub sheet_edge: Option<Color32>,
    pub on_fill: Option<Color32>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn base(
    dark: bool,
    ground: u32,
    surface: u32,
    ink: u32,
    route: u32,
    added: u32,
    changed: u32,
    removed: u32,
) -> Base {
    Base {
        ground: hex(ground),
        surface: hex(surface),
        ink: hex(ink),
        route: hex(route),
        added: hex(added),
        changed: hex(changed),
        removed: hex(removed),
        dark,
        given: Given::default(),
    }
}

pub(super) fn given(look: Look) -> Base {
    match look {
        Look::Dark => base(
            true, 0x161A1F, 0x1F242B, 0xE3E8EE, 0x6FA8E6, 0x5FC48C, 0xE3B256, 0xF27C70,
        ),
        Look::Light => base(
            false, 0xEEF1F4, 0xFFFFFF, 0x1C232B, 0x2A63A0, 0x1F7446, 0x8C5A0B, 0xB23327,
        ),
        Look::HighContrast => high_contrast(),
        Look::FutureNeon => with(
            base(
                true, 0x0A0A16, 0x13132A, 0xF0EEFF, 0x2DE2FF, 0x4DFFA6, 0xFFD84D, 0xFF6B8B,
            ),
            // Deep violet under the line of light along the bar's foot.
            Given {
                bar: Some(hex(0x15112E)),
                ..Given::default()
            },
        ),
        Look::LegalPad => with(
            base(
                false, 0xFBF3A0, 0xFFF9C9, 0x14213D, 0x1B46A8, 0x1B5E34, 0x7A4300, 0xA3211B,
            ),
            // A deeper yellow where the pad is bound, and controls outlined
            // in blue-black ink, darker than an outline needs to be.
            Given {
                bar: Some(hex(0xF5EA8C)),
                outline: Some(hex(0x2A3A66)),
                ..Given::default()
            },
        ),
        // Removed is lighter than FFB3B3 and secondary text set lighter
        // than worked out, so they keep 4.5:1 over the grid where it is
        // strong enough to see on the lighter blue of the project view.
        Look::Blueprint => with(
            base(
                true, 0x103A6E, 0x16477F, 0xF4F8FF, 0xFFE066, 0x9DF5BC, 0xFFD08A, 0xFFC6C6,
            ),
            Given {
                bar: Some(hex(0x0B2E59)),
                muted: Some(hex(0xD2DCEA)),
                ..Given::default()
            },
        ),
        // Secondary text a dimmer phosphor, set brighter than worked out so
        // the scanlines and glows can show behind it; removed is as light
        // as it is for the glows over the session bar.
        Look::GreenScreen => with(
            base(
                true, 0x030B05, 0x07150B, 0x7CFF9B, 0xFFC14D, 0xB6FF6A, 0xFFD84D, 0xFF8573,
            ),
            Given {
                bar: Some(hex(0x0A1F10)),
                muted: Some(hex(0x5FC77A)),
                ..Given::default()
            },
        ),
        Look::Chalkboard => with(
            base(
                true, 0x25382C, 0x2C4234, 0xF6F3E9, 0xFFE27A, 0xB5EDAE, 0xFFC896, 0xFFB0B5,
            ),
            // The board's wooden frame along the top, as its ledge along
            // the foot.
            Given {
                bar: Some(hex(0x5A3D26)),
                ..Given::default()
            },
        ),
        Look::Cartoon => cartoon(),
        Look::Whiteboard => more::whiteboard(),
        Look::Anime => more::anime(),
        Look::Denim => more::denim(),
        Look::Nature => more::nature(),
    }
}

pub(super) fn with(b: Base, given: Given) -> Base {
    Base { given, ..b }
}

/// Flat bright fills, one to each part of the window, in heavy black
/// outlines, and the ink on every one of them, buttons' too.
fn cartoon() -> Base {
    let ink = hex(0x15151B);
    let on = |fill: u32| {
        Some(Paint {
            fill: hex(fill),
            text: ink,
        })
    };
    with(
        base(
            false, 0xFFF8EA, 0xFFFDF6, 0x15151B, 0x2B2BB8, 0x0E5A2B, 0x6B3A00, 0x9A1B1B,
        ),
        Given {
            bar: Some(hex(0xFFD21F)),
            list: Some(hex(0x86D0FF)),
            strip: Some(hex(0xBDF3C6)),
            field: Some(Color32::WHITE),
            // Lighter than FF9EC4, where added and removed fell under 4.5:1.
            band: on(0xFFA8CC),
            header: on(0xD9CCFF),
            primary: on(0xFF8FBF),
            danger: on(0xFF8A65),
            badge: on(0xD9CCFF),
            tag: on(0x86E07A),
            shown: on(0xFFFFFF),
            row: on(0xFFD3E0),
            tick: on(0xFFD21F),
            selection: Some(hex(0xFFD21F)),
            outline: Some(ink),
            border: Some(ink),
            sheet_edge: Some(ink),
            on_fill: Some(ink),
            ..Given::default()
        },
    )
}

/// Black and white with a yellow accent, for low vision: no grey under
/// controls, outlines and edges as plain as the ink, and every text 7:1
/// or more, placeholder text too.
fn high_contrast() -> Base {
    let white = Some(Color32::WHITE);
    Base {
        given: Given {
            control: Some(Color32::BLACK),
            muted: Some(hex(0xC8C8C8)),
            faint: Some(hex(0x9A9A9A)),
            bar: Some(Color32::BLACK),
            outline: white,
            border: white,
            sheet_edge: white,
            ..Given::default()
        },
        ..base(
            true, 0x000000, 0x000000, 0xFFFFFF, 0xFFE600, 0x7CFF7C, 0xFFC400, 0xFF9A8F,
        )
    }
}

/// The palette of `look`, worked out on first use and kept.
pub fn of(look: Look) -> &'static Palette {
    static ALL: OnceLock<Vec<Palette>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        Look::ALL
            .iter()
            .map(|l| {
                let b = given(*l);
                let shadows = super::visuals::shadows(*l, b.dark, b.route, b.ink);
                // What the drawing puts down depends on the fills alone,
                // which the marks worked out against it leave as they are.
                let fills = contrast::work_out(&b, &shadows, &[]);
                let drawn = super::decor::strongest_on(*l, &fills);
                let drawn: Vec<Color32> = drawn.into_iter().map(|(_, c)| c).collect();
                contrast::work_out(&b, &shadows, &drawn)
            })
            .collect()
    });
    &all[look as usize]
}
