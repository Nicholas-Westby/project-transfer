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
        Look::Dark => with(
            base(
                true, 0x101621, 0x1A2332, 0xF1F5FC, 0x8FBAFF, 0x61DFAB, 0xFFCB75, 0xFF938F,
            ),
            Given {
                bar: Some(hex(0x202E45)),
                strip: Some(hex(0x151E2D)),
                control: Some(hex(0x263449)),
                muted: Some(hex(0xB3C1D8)),
                ..Given::default()
            },
        ),
        Look::Light => with(
            base(
                false, 0xEDF2FA, 0xFFFFFF, 0x182539, 0x2054B4, 0x11724D, 0x864B05, 0xB3283F,
            ),
            Given {
                bar: Some(hex(0xDEE9FB)),
                strip: Some(hex(0xE4ECF8)),
                field: Some(hex(0xF6F9FF)),
                control: Some(hex(0xF0F5FF)),
                muted: Some(hex(0x4D5F78)),
                ..Given::default()
            },
        ),
        Look::HighContrast => high_contrast(),
        Look::FutureNeon => with(
            base(
                true, 0x09091D, 0x14112F, 0xF5F2FF, 0x2DE2FF, 0x57FFC5, 0xFFDC75, 0xFF91AC,
            ),
            // Deep violet under the line of light along the bar's foot.
            Given {
                bar: Some(hex(0x191134)),
                control: Some(hex(0x272047)),
                muted: Some(hex(0xC1B9EE)),
                ..Given::default()
            },
        ),
        Look::LegalPad => with(
            base(
                false, 0xFAECAF, 0xFFFADE, 0x222D4A, 0x2148A2, 0x23603D, 0x78420E, 0xAA2637,
            ),
            // A deeper yellow where the pad is bound, and controls outlined
            // in blue-black ink, darker than an outline needs to be.
            Given {
                bar: Some(hex(0xF9E497)),
                control: Some(hex(0xFFF5C9)),
                field: Some(hex(0xFFFEED)),
                outline: Some(hex(0x495677)),
                ..Given::default()
            },
        ),
        Look::Blueprint => with(
            base(
                true, 0x0B3057, 0x103F70, 0xF6FCFF, 0xFFE586, 0x90F4DB, 0xFFD2A3, 0xFFB7C2,
            ),
            Given {
                bar: Some(hex(0x092645)),
                muted: Some(hex(0xC1DEF6)),
                control: Some(hex(0x174773)),
                ..Given::default()
            },
        ),
        // Secondary text a dimmer phosphor, set brighter than worked out so
        // the scanlines and glows can show behind it; removed is as light
        // as it is for the glows over the session bar.
        Look::GreenScreen => with(
            base(
                true, 0x020D0B, 0x061E15, 0x9AFFBC, 0xFFCD71, 0xC0FF86, 0xFFE578, 0xFF9C88,
            ),
            Given {
                bar: Some(hex(0x092419)),
                muted: Some(hex(0x74DDA0)),
                control: Some(hex(0x103223)),
                ..Given::default()
            },
        ),
        Look::Chalkboard => with(
            base(
                true, 0x132C29, 0x203E37, 0xFAF8EC, 0xFFE394, 0xA4EDC2, 0xFFCE98, 0xFFACB4,
            ),
            Given {
                bar: Some(hex(0x19332F)),
                control: Some(hex(0x294B42)),
                muted: Some(hex(0xC2D5C8)),
                ..Given::default()
            },
        ),
        Look::Cartoon => cartoon(),
        Look::Whiteboard => more::whiteboard(),
        Look::Anime => more::anime(),
        Look::Denim => more::denim(),
        Look::Nature => more::nature(),
        Look::Bubbles => more::bubbles(),
    }
}

pub(super) fn with(b: Base, given: Given) -> Base {
    Base { given, ..b }
}

/// Flat bright fills, one to each part of the window, in heavy black
/// outlines, and the ink on every one of them, buttons' too.
fn cartoon() -> Base {
    let ink = hex(0x191729);
    let on = |fill: u32| {
        Some(Paint {
            fill: hex(fill),
            text: ink,
        })
    };
    with(
        base(
            false, 0xFFF4DE, 0xFFFCF4, 0x191729, 0x3328AB, 0x0E5A42, 0x763A0D, 0x991D41,
        ),
        Given {
            bar: Some(hex(0xFFD64D)),
            list: Some(hex(0x98DAFF)),
            strip: Some(hex(0xAFF0D5)),
            control: Some(hex(0xFFF7E4)),
            field: Some(Color32::WHITE),
            band: on(0xFFB4D0),
            header: on(0xD9CCFF),
            primary: on(0xFF93B5),
            danger: on(0xFF8A65),
            badge: on(0xD9CCFF),
            tag: on(0x86E07A),
            shown: on(0xFFFFFF),
            row: on(0xFFD3E0),
            tick: on(0xFFD64D),
            selection: Some(hex(0xFFD64D)),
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
            muted: Some(hex(0xD6DCE8)),
            faint: Some(hex(0x9A9A9A)),
            bar: Some(Color32::BLACK),
            outline: white,
            border: white,
            sheet_edge: white,
            ..Given::default()
        },
        ..base(
            true, 0x000000, 0x000000, 0xFFFFFF, 0xFFE600, 0x74FFBE, 0xFFBC64, 0xFF9BAE,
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
