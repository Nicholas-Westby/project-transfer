//! What a look changes about how controls are drawn besides their colours
//! (`Form`), and the shadow or glow round its sheets and menus.

use super::{CONTROL_RADIUS, Look, SHEET_RADIUS, decor};
use egui::Color32;
use egui::epaint::Shadow;

/// How a look draws its controls, besides their colours. Widths are in
/// points and whole: egui makes room for a frame's outline in whole
/// points, so a state with a fractional one would move what stands beside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Form {
    /// A control's outline at rest.
    pub outline: f32,
    /// The ring round what has the keyboard, and round what is pressed.
    pub ring: f32,
    pub radius: u8,
    pub sheet_radius: u8,
    /// A sheet's edge, and a menu's.
    pub edge: f32,
    pub sheet_shadow: Shadow,
    pub menu_shadow: Shadow,
    /// Room kept along the foot of the session bar, and of the activity
    /// strip, and under a sheet's title, for what the look draws there.
    pub bar_room: i8,
    pub strip_room: i8,
    pub title_room: f32,
    /// Room the project list keeps above and below its rows, for what the
    /// look draws round the shown one.
    pub row_room: i8,
    /// Everything is outlined heavily, so an outline cannot mark focus:
    /// outlines are whole pixels and the same in every state, and the look
    /// draws the ring round what has the keyboard itself, heavier than an
    /// outline, with a second one outside it.
    pub heavy: bool,
}

/// How strong a menu's glow is at its brightest, where it lies beside
/// text.
pub const MENU_GLOW: f32 = 0.08;

/// A glow of `color`, `alpha` strong at its brightest, round a sheet or a
/// menu in place of a shadow.
fn glow(color: Color32, alpha: f32, blur: u8) -> Shadow {
    Shadow {
        offset: [0, 0],
        blur,
        spread: 1,
        color: color.gamma_multiply(alpha),
    }
}

/// The shadow round a sheet and the one round a menu or a tooltip in
/// `look`, from the colours it is given: a palette works its edges out
/// against them before it is made.
pub fn shadows(look: Look, dark: bool, route: Color32, ink: Color32) -> [Shadow; 2] {
    let shadow = |y: i8, blur: u8, alpha: u8| Shadow {
        offset: [0, y],
        blur,
        spread: 0,
        color: Color32::from_black_alpha(alpha),
    };
    let plain = [
        shadow(8, 28, if dark { 110 } else { 40 }),
        shadow(4, 12, if dark { 90 } else { 30 }),
    ];
    let flat = |at: i8, color: Color32| Shadow {
        offset: [at, at],
        blur: 0,
        spread: 0,
        color,
    };
    match look {
        Look::Dark
        | Look::Light
        | Look::Blueprint
        | Look::Chalkboard
        | Look::Denim
        | Look::Bubbles => plain,
        // A shadow cannot show on black; the white edges do its work.
        Look::HighContrast => [Shadow::NONE; 2],
        // A menu's glow lies over what is beside it, text too, so it is
        // as faint as the drawing's strongest colour allows (`decor`).
        Look::FutureNeon => [glow(route, 0.3, 40), glow(route, MENU_GLOW, 16)],
        // Paper lifted off the pad: warm, soft and low.
        Look::LegalPad => [
            Shadow {
                offset: [3, 10],
                blur: 26,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(80, 60, 0, 70),
            },
            plain[1],
        ],
        Look::GreenScreen => [glow(ink, 0.22, 36), glow(ink, MENU_GLOW, 16)],
        // A flat black shadow, set off, as a drawing's would be.
        Look::Cartoon => [flat(6, ink), flat(3, ink)],
        // Paper held flat to the board by magnets: a short, close shadow.
        Look::Whiteboard => [shadow(4, 14, 46), shadow(2, 8, 34)],
        // A cel's shadow: hard-edged, set off, in the ink but faint.
        Look::Anime => [
            flat(6, ink.gamma_multiply(0.3)),
            flat(3, ink.gamma_multiply(0.3)),
        ],
        // Under leaves: soft, low and a little green.
        Look::Nature => [
            Shadow {
                offset: [0, 8],
                blur: 26,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(40, 50, 20, 60),
            },
            plain[1],
        ],
    }
}

/// The form of `look`.
pub fn form(look: Look) -> Form {
    let p = super::palettes::of(look);
    let [sheet_shadow, menu_shadow] = shadows(look, p.dark, p.route, p.ink);
    let plain = Form {
        outline: 1.0,
        ring: super::FOCUS_RING,
        radius: CONTROL_RADIUS,
        sheet_radius: SHEET_RADIUS,
        edge: 1.0,
        sheet_shadow,
        menu_shadow,
        bar_room: 0,
        strip_room: 0,
        title_room: 0.0,
        row_room: 0,
        heavy: false,
    };
    match look {
        Look::Dark | Look::Light => plain,
        Look::HighContrast => Form {
            radius: 4,
            sheet_radius: 8,
            outline: 2.0,
            ring: 3.0,
            edge: 2.0,
            ..plain
        },
        Look::FutureNeon => Form {
            radius: 4,
            bar_room: decor::NEON_BAR,
            row_room: decor::ROW_ROOM,
            ..plain
        },
        Look::LegalPad => Form {
            radius: 4,
            sheet_radius: 5,
            outline: 2.0,
            ring: 3.0,
            bar_room: decor::LEGAL_BAR,
            ..plain
        },
        Look::Blueprint => Form {
            radius: 3,
            sheet_radius: 4,
            bar_room: decor::BLUEPRINT_BAR,
            row_room: decor::ROW_ROOM,
            ..plain
        },
        Look::GreenScreen => Form {
            radius: 2,
            sheet_radius: 4,
            ..plain
        },
        Look::Chalkboard => Form {
            radius: 3,
            bar_room: decor::CHALK_BAR,
            strip_room: decor::LEDGE,
            row_room: decor::ROW_ROOM,
            ..plain
        },
        Look::Cartoon => Form {
            outline: 2.0,
            ring: 4.0,
            radius: 10,
            sheet_radius: 16,
            edge: 2.0,
            bar_room: decor::CARTOON_BAR,
            title_room: decor::CARTOON_TITLE,
            heavy: true,
            ..plain
        },
        Look::Whiteboard => Form {
            bar_room: decor::WHITEBOARD_BAR,
            row_room: decor::ROW_ROOM,
            ..plain
        },
        // Round, soft cels in a bold line: sheets and menus are edged in
        // the ink, two points wide.
        Look::Anime => Form {
            radius: 10,
            sheet_radius: 14,
            edge: 2.0,
            title_room: decor::ANIME_TITLE,
            row_room: decor::ROW_ROOM,
            ..plain
        },
        Look::Denim => Form {
            bar_room: decor::DENIM_BAR,
            title_room: decor::DENIM_TITLE,
            ..plain
        },
        Look::Bubbles => Form {
            radius: 12,
            sheet_radius: 18,
            ..plain
        },
        Look::Nature => Form {
            radius: 8,
            sheet_radius: 14,
            bar_room: decor::NATURE_BAR,
            row_room: decor::ROW_ROOM,
            ..plain
        },
    }
}
