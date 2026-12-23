//! Explanations that a pointer, the keyboard and a screen reader all reach.
//! egui shows a tooltip only under a still pointer; these show it also
//! while the control has the keyboard, say why a control is off, and let a
//! badge open what it means. clippy.toml holds the rest of the app to them.

use super::theme::{self, Palette};
use super::widgets::BADGE_PAD;
use egui::{Button, Popup, PopupKind, Response, RichText, Ui, WidgetText, vec2};

/// `r` explained by `text`: under the pointer, beside `r` while it has the
/// keyboard, and to a screen reader as its description (egui sets that).
#[allow(clippy::disallowed_methods)]
pub fn tip(r: Response, text: impl Into<WidgetText>) -> Response {
    let text = text.into();
    // Not over a menu the control opens, which shows where a tooltip would
    // and goes by the same id: not once it is open, nor as it opens.
    let menu = r.clicked() || egui::Popup::is_any_open(&r.ctx);
    if r.has_focus() && !r.hovered() && !menu {
        // An id of its own: a menu the control opens goes by the one egui
        // gives its tooltip, and the two would clash as the menu closes.
        let shown = text.clone();
        Popup::from_response(&r)
            .kind(PopupKind::Tooltip)
            .id(r.id.with("keyboard tip"))
            .width(r.ctx.global_style().spacing.tooltip_width)
            .show(|ui| ui.label(shown));
    }
    r.on_hover_text(text)
}

/// `r`, off for the reason `why`, which shows under the pointer and is its
/// description. An off control takes no focus, so a keyboard never brings
/// the tooltip: where the reason is said nowhere else, put it in words
/// beside the control too (`reason`).
#[allow(clippy::disallowed_methods)]
pub fn off(r: Response, why: impl Into<WidgetText>) -> Response {
    let why = why.into();
    // Kept on while it has the keyboard: the reason shows beside it then.
    if super::held::holds(&r) {
        return tip(r, why);
    }
    if !r.enabled() {
        let said = why.text().to_owned();
        r.ctx
            .accesskit_node_builder(r.id, |n| n.set_description(said));
    }
    r.on_disabled_hover_text(why)
}

/// Why a control is off, in small words where it can be read.
pub fn reason(ui: &mut Ui, why: &str) -> Response {
    let muted = Palette::of(ui.ctx()).muted();
    super::rows::words(ui, RichText::new(why).small().color(muted))
}

/// A badge such as "Primary" whose meaning `about` is said nowhere else: a
/// small button that opens it in a box (Escape or a click elsewhere closes
/// it), shows it under the pointer and says it to a screen reader.
pub fn badge(ui: &mut Ui, text: &str, about: impl Into<String>) -> Response {
    let about = about.into();
    let badge = Palette::of(ui.ctx()).badge;
    let words = RichText::new(text).small().color(badge.text);
    let wide = super::widgets::text_width(ui, words.clone()) + 2.0 * f32::from(BADGE_PAD);
    super::rows::room_for(ui, wide.min(ui.max_rect().width()));
    let button = Button::new(words)
        .fill(badge.fill)
        .corner_radius(theme::form(ui.ctx()).radius);
    let r = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding = vec2(f32::from(BADGE_PAD), 1.0);
            ui.add(button)
        })
        .inner;
    let popup = Popup::from_toggle_button_response(&r);
    let open = super::said::popup(&r, popup)
        .show(|ui| {
            ui.set_max_width(320.0);
            ui.label(&about);
        })
        .is_some();
    super::said::expanded(&r, open);
    if !open {
        return tip(r, about);
    }
    let said = about;
    r.ctx
        .accesskit_node_builder(r.id, |n| n.set_description(said));
    r
}

/// `badge` on the row of `row`, named after it, as other rows have one
/// with the same words.
pub fn row_badge(ui: &mut Ui, text: &str, row: &str, about: impl Into<String>) -> Response {
    let r = badge(ui, text, about);
    super::said::named(r, &format!("{text}, {row}"))
}

/// `tip` and `off` as methods, to read in a chain as egui's own did.
pub trait Tips {
    fn tip(self, text: impl Into<WidgetText>) -> Response;
    fn off(self, why: impl Into<WidgetText>) -> Response;
}

impl Tips for Response {
    fn tip(self, text: impl Into<WidgetText>) -> Response {
        tip(self, text)
    }

    fn off(self, why: impl Into<WidgetText>) -> Response {
        off(self, why)
    }
}
