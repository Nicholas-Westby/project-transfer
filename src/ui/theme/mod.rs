//! The app's themes. Each look (`looks`) has a palette (`palettes`, worked
//! out by `contrast` so every look passes the same contrast rules by
//! construction), a form (`forms`), egui styles made from them (`visuals`),
//! its drawing (`decor`) and the bundled fonts. Choosing a theme sets the
//! style of the egui theme it is drawn from and notes the choice in the
//! context, where `Palette::of` and the drawing code read it.

pub mod contrast;
pub mod decor;
mod fonts;
mod forms;
mod looks;
mod palettes;
pub mod states;
pub mod visuals;

use crate::model::ThemeChoice;
use egui::{Color32, Context, FontFamily, Id, TextStyle, Theme, ThemePreference};

pub use looks::Look;
pub use visuals::Form;

/// Dark's and Light's corners; what draws asks the look's (`form`).
const CONTROL_RADIUS: u8 = 6;
const SHEET_RADIUS: u8 = 10;
/// How wide the ring round what has the keyboard is.
pub const FOCUS_RING: f32 = 2.0;

/// The family for headings and the project title.
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// Use the same weight to measure a transfer action and draw it.
pub fn action_font() -> egui::FontId {
    egui::FontId::new(14.0, semibold())
}

pub fn title_style() -> TextStyle {
    TextStyle::Name("title".into())
}

/// A fill and the text drawn on it, chosen together for contrast.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    pub fill: Color32,
    pub text: Color32,
}

/// A look's colours: the ones it is given and the ones worked out from
/// them. `Palette::of` reads it from a table made once, so it is cheap
/// enough for every widget to call every frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub ground: Color32,
    pub surface: Color32,
    pub ink: Color32,
    pub route: Color32,
    pub added: Color32,
    pub changed: Color32,
    pub removed: Color32,
    pub dark: bool,
    /// The project list's fill, and the activity strip's.
    pub list: Color32,
    pub strip: Color32,
    /// Behind what is typed in a field, and behind command output.
    pub field: Color32,
    /// The main button of a view or sheet, and one that removes.
    pub primary: Paint,
    pub danger: Paint,
    /// A badge that says more when opened (`tips::badge`), and a tag whose
    /// words say all there is (`widgets::badge`), which some looks colour
    /// apart.
    pub badge: Paint,
    pub tag: Paint,
    /// The shown project's row, and a row ticked to transfer.
    pub shown: Paint,
    pub row: Paint,
    /// A ticked box and its check.
    pub tick: Paint,
    /// A band behind a sheet's title, and behind a section heading, in
    /// the looks that have them.
    pub band: Option<Paint>,
    pub header: Option<Paint>,
    muted: Color32,
    faint: Color32,
    border: Color32,
    /// A control's outline, 3:1 against what is around it.
    pub outline: Color32,
    /// A control's fill at rest, under the pointer, pressed (and focused),
    /// and open, each a clear step from the others (`states`).
    pub control: Color32,
    pub hover: Color32,
    pub press: Color32,
    pub open: Color32,
    bar: Color32,
    /// The chosen one of a row of choices, and selected text.
    pub selection: Color32,
    /// A row without a fill of its own on the list, under the pointer and
    /// pressed, as clearly apart.
    pub clear_hover: Color32,
    pub clear_press: Color32,
    /// A sheet's edge, 3:1 against the window dimmed behind it, and a
    /// menu's or a tooltip's outline against the window beside one, each
    /// under its own shadow or glow (`contrast::beside_sheet`, `beside_menu`).
    pub sheet_edge: Color32,
    pub menu_edge: Color32,
    /// What dims the window behind a sheet.
    pub dim: Color32,
    /// The file viewer's band behind a changed line, what stands out from
    /// it where the line differs, and the gap facing a line only the other
    /// copy has.
    pub band_changed: Color32,
    pub part_changed: Color32,
    pub gap: Color32,
    /// What is this computer's and what is the other one's. Never the only
    /// sign: a mark's shape says it too. What both changed is `changed`.
    pub here: Color32,
    pub there: Color32,
}

pub(crate) fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// `a` moved toward `b` by `t`, kept opaque so text over it stays crisp.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

impl Palette {
    /// The palette the window shows now.
    pub fn of(ctx: &Context) -> Palette {
        *palettes::of(look(ctx))
    }

    /// The palette of `look`.
    pub fn look(look: Look) -> &'static Palette {
        palettes::of(look)
    }

    /// Secondary text: 5:1 at least on every plain fill.
    pub fn muted(&self) -> Color32 {
        self.muted
    }

    /// Placeholder text in empty fields, below secondary text so it never
    /// reads as a typed value, and still 4.5:1.
    pub fn faint(&self) -> Color32 {
        self.faint
    }

    /// Hairlines between areas: decoration, so they stay faint.
    pub fn border(&self) -> Color32 {
        self.border
    }

    /// The session bar.
    pub fn bar(&self) -> Color32 {
        self.bar
    }

    /// Text drawn on the main button's fill.
    pub fn on_fill(&self) -> Color32 {
        self.primary.text
    }

    /// A quiet tint for selected rows.
    pub fn route_tint(&self) -> Color32 {
        self.row.fill
    }

    /// What to draw on `fill`, such as a check in a box filled with a
    /// status colour: the ink or the surface, whichever stands out more.
    pub fn on(&self, fill: Color32) -> Color32 {
        let ratio = contrast::ratio;
        match ratio(self.ink, fill) >= ratio(self.surface, fill) {
            true => self.ink,
            false => self.surface,
        }
    }
}

/// Where the choice is kept in the context.
fn chosen_id() -> Id {
    Id::unique("theme choice")
}

/// The theme chosen, once `apply` has run.
pub fn chosen(ctx: &Context) -> Option<ThemeChoice> {
    ctx.data(|d| d.get_temp(chosen_id()))
}

/// The look the window shows now. Before a choice is applied, Dark or
/// Light as egui's theme says.
pub fn look(ctx: &Context) -> Look {
    Look::of(chosen(ctx).unwrap_or(ThemeChoice::System), ctx.theme())
}

/// The form of the look the window shows now.
pub fn form(ctx: &Context) -> Form {
    visuals::form(look(ctx))
}

/// Installs the fonts and the plain dark and light styles; call once per
/// context.
pub fn install(ctx: &Context) {
    ctx.set_fonts(fonts::fonts());
    let ppp = ctx.pixels_per_point();
    ctx.set_style_of(Theme::Dark, visuals::style(Look::Dark, ppp));
    ctx.set_style_of(Theme::Light, visuals::style(Look::Light, ppp));
}

/// Shows `choice`: the style of the egui theme it is drawn from becomes
/// its own, at the window's pixel density, and the choice is noted for
/// `Palette::of`. The pass this is called in began in the old style, so
/// it is run again and never shown with the two mixed.
pub fn apply(ctx: &Context, choice: ThemeChoice) {
    ctx.request_discard("the theme changed");
    ctx.data_mut(|d| d.insert_temp(chosen_id(), choice));
    let dark = Look::of(choice, Theme::Dark);
    let light = Look::of(choice, Theme::Light);
    let ppp = ctx.pixels_per_point();
    ctx.set_style_of(Theme::Dark, visuals::style(on(dark, Theme::Dark), ppp));
    ctx.set_style_of(Theme::Light, visuals::style(on(light, Theme::Light), ppp));
    ctx.set_theme(preference(choice));
}

/// `look` if it is drawn from `theme`, else that theme's plain look.
fn on(look: Look, theme: Theme) -> Look {
    match (look.theme() == theme, theme) {
        (true, _) => look,
        (false, Theme::Dark) => Look::Dark,
        (false, Theme::Light) => Look::Light,
    }
}

pub fn preference(choice: ThemeChoice) -> ThemePreference {
    match choice {
        ThemeChoice::System => ThemePreference::System,
        c => match Look::of(c, Theme::Dark).theme() {
            Theme::Dark => ThemePreference::Dark,
            Theme::Light => ThemePreference::Light,
        },
    }
}

#[cfg(test)]
#[path = "access_tests.rs"]
mod access_tests;
#[cfg(test)]
#[path = "given_tests.rs"]
mod given_tests;
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
