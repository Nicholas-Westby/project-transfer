//! How wide the project list is: the sizes Settings offers, a width just
//! asked for but not saved yet, and the width that shows every name in
//! full. Whatever the setting, the project beside the list keeps its room.

use super::project_order::SAVE_WAIT;
use super::theme::Palette;
use super::{App, changes_words, remote_projects};
use crate::core::{Action, UiState};
use crate::model::ListWidth;
use egui::{RichText, TextStyle, TextWrapMode, Ui, WidgetText};
use std::time::Instant;

/// The least the list can be: its heading needs this much.
pub const SMALL: f32 = 230.0;
pub const MEDIUM: f32 = 300.0;
/// What the project beside the list always keeps.
const PROJECT_ROOM: f32 = 600.0;
/// The list's margin either side of its rows, as `projects_list` draws it.
pub const MARGIN: i8 = 12;
/// The box before a name while several projects are ticked.
pub const TICK: f32 = 14.0;
/// The room before the headings and before the name of a project only on
/// the other computer: they start where the name in a row's button does.
pub const INDENT: f32 = 12.0;

/// A width just asked for, which the list shows until the settings have
/// it, so it doesn't jump back while it is saved.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub width: ListWidth,
    at: Instant,
}

/// Where the list is this frame and how far its edge may go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    /// Where the list starts: the window's left edge.
    pub left: f32,
    pub width: f32,
    /// The most the window leaves the list.
    pub widest: f32,
}

/// The widest the list may be in a window `window` points wide.
pub fn widest(window: f32) -> f32 {
    (window - PROJECT_ROOM).max(SMALL)
}

/// `width` in whole points, kept between the smallest list and `widest`.
/// One that isn't a number makes a small list.
pub fn kept(width: f32, widest: f32) -> f32 {
    if !width.is_finite() {
        return SMALL;
    }
    width.round().clamp(SMALL, widest.max(SMALL))
}

impl App {
    /// The width setting in force: one just asked for, or the saved one.
    pub(super) fn width_setting(&self, s: &UiState) -> ListWidth {
        self.view
            .width_asked
            .as_ref()
            .map_or(s.me.list_width, |a| a.width)
    }

    /// The list's size this frame, with `ui` the window before the list is
    /// added. A resizable list's edge has its say first, so a drag shows in
    /// the frame that made it.
    pub(super) fn list_size(&mut self, ui: &Ui, s: &UiState) -> Size {
        let window = ui.available_rect_before_wrap();
        let widest = widest(window.width());
        let setting = self.width_setting(s);
        let wanted = match setting {
            ListWidth::Small => SMALL,
            ListWidth::Medium => MEDIUM,
            ListWidth::FitContent => fit(ui, s),
            ListWidth::Resizable(w) => w,
        };
        let mut size = Size {
            left: window.left(),
            width: kept(wanted, widest),
            widest,
        };
        if matches!(setting, ListWidth::Resizable(_)) {
            size.width = self.edge_input(ui, s, size);
        }
        self.view.list_shown = size.width;
        size
    }

    /// Saves `width`, showing it at once.
    pub(super) fn ask_width(&mut self, width: ListWidth) {
        self.act(Action::SetListWidth(width));
        self.view.width_asked = Some(Asked {
            width,
            at: Instant::now(),
        });
    }

    /// Forgets the width asked for once the settings have it, or once they
    /// have clearly not taken it and the activity strip says why.
    pub(super) fn settle_width(&mut self, s: &UiState) {
        if let Some(a) = &self.view.width_asked
            && (a.width == s.me.list_width || a.at.elapsed() > SAVE_WAIT)
        {
            self.view.width_asked = None;
        }
    }
}

/// The width that shows every name in the list in full: each project's row
/// with the box it gets while ticking and its mark, and, while the list
/// shows them, the projects only on the other computer beside their Pull
/// button or their box. It keeps room for the scroll bar, so a long list
/// cuts nothing either.
pub fn fit(ui: &Ui, s: &UiState) -> f32 {
    let pal = Palette::of(ui.ctx());
    let spacing = ui.spacing();
    let gap = spacing.icon_spacing;
    let padding = 2.0 * spacing.button_padding.x;
    let wide = |text: WidgetText, style: TextStyle| {
        let laid = text.into_galley(ui, Some(TextWrapMode::Extend), f32::INFINITY, style);
        laid.size().x
    };
    // The box, the name and what pushes a mark to the right, with a gap
    // after each but the last, as a row's button lays them out.
    let ticked = |name: &str| padding + TICK + gap + wide(name.into(), TextStyle::Button) + gap;
    let mut need: f32 = 0.0;
    for p in &s.projects {
        let mark = changes_words::mark(s, p.id, &pal).map_or(0.0, |m| {
            gap + wide(RichText::new(m.text).small().into(), TextStyle::Small)
        });
        need = need.max(ticked(&p.name) + mark);
    }
    let pull = padding + wide("Pull".into(), TextStyle::Button);
    for (_, name) in remote_projects::showing(s) {
        let named = wide(name.as_str().into(), TextStyle::Body);
        let beside_pull = INDENT + named + spacing.item_spacing.x + pull;
        need = need.max(beside_pull).max(ticked(&name));
    }
    let margins = 2.0 * f32::from(MARGIN);
    (need + margins + spacing.scroll.allocated_width()).ceil()
}
