//! Explanations that a pointer, the keyboard and a screen reader all reach.
//! egui shows a tooltip only under a still pointer; these show it also
//! while the control has the keyboard, say why a control is off, and let a
//! badge open what it means. clippy.toml holds the rest of the app to them.

use super::theme::{self, Palette};
use super::widgets::BADGE_PAD;
use egui::{Button, Context, Frame, Id, Label, Popup, PopupKind, Rect, RectAlign, Response};
use egui::{RichText, Tooltip, Ui, WidgetText, vec2};

/// How wide the explanation of a menu's item is, and how narrow it can get
/// beside the menu before it is too long a column to read.
const ITEM: std::ops::RangeInclusive<f32> = 160.0..=360.0;
/// From the menu to the explanation beside it.
const BESIDE: f32 = 4.0;

/// How wide a tip gets where the window has the room, as egui has it.
const WIDEST: f32 = 500.0;
/// Between a tip as wide as the window and the window's edges.
const CLEAR: f32 = 8.0;

/// Holds every tip to the window's width, which egui doesn't: zoomed in,
/// the smallest window is narrower than a tip gets.
pub fn fit(ctx: &Context) {
    let style = ctx.global_style();
    let around = Frame::popup(&style).total_margin().sum().x + CLEAR;
    let wide = (ctx.content_rect().width() - around).clamp(0.0, WIDEST);
    if style.spacing.tooltip_width != wide {
        ctx.all_styles_mut(|s| s.spacing.tooltip_width = wide);
    }
}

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
            // A click is for what it lies over, as under one of egui's own.
            .interactable(false)
            .width(r.ctx.global_style().spacing.tooltip_width)
            .show(|ui| ui.label(shown));
    }
    r.on_hover_text(text)
}

/// `tip` for `r`, an item of a menu that is open. `text` shows beside the
/// menu, as under the item it would lie over the ones to go to next. A
/// window with no room there shows it under the item, to the pointer alone.
pub fn item(r: Response, text: impl Into<WidgetText>) -> Response {
    let has_it = r.has_focus();
    item_lit(r, text, has_it)
}

/// `item` in a menu that keeps the keyboard in a field: `lit` says that the
/// keys of that are at this one.
#[allow(clippy::disallowed_methods)]
pub fn item_lit(r: Response, text: impl Into<WidgetText>, lit: bool) -> Response {
    let text = text.into();
    super::said::described(&r, text.text());
    let words = |ui: &mut Ui, wide: f32| {
        ui.set_max_width(wide);
        ui.add(Label::new(text.clone()).wrap());
    };
    let window = r.ctx.content_rect();
    let menu = r.ctx.memory(|m| m.area_rect(r.layer_id.id));
    let menu = menu.unwrap_or(r.rect);
    let frame = Frame::popup(&r.ctx.global_style()).total_margin().sum().x;
    let left = menu.left() - window.left() - BESIDE - frame;
    let right = window.right() - menu.right() - BESIDE - frame;
    let wide = left.max(right).min(*ITEM.end());
    if wide < *ITEM.start() {
        return r.on_hover_ui(|ui| words(ui, *ITEM.end()));
    }
    let (top, bottom) = match right >= wide {
        true => (RectAlign::RIGHT_START, [RectAlign::RIGHT_END]),
        false => (RectAlign::LEFT_START, [RectAlign::LEFT_END]),
    };
    let at = Rect::from_x_y_ranges(menu.x_range(), r.rect.y_range());
    // One at a time: of the item the pointer rests on, or else of the one
    // with the keyboard, in the same place.
    let (pointed, now) = (r.layer_id.id.with("pointed"), r.ctx.cumulative_pass_nr());
    let mut tip = Tooltip::for_enabled(&r);
    let popup = tip.popup.anchor(at).gap(BESIDE).width(wide);
    tip.popup = popup.align(top).align_alternatives(&bottom);
    if tip.show(|ui| words(ui, wide)).is_some() {
        r.ctx.data_mut(|d| d.insert_temp(pointed, now));
    }
    let last: Option<u64> = r.ctx.data(|d| d.get_temp(pointed));
    if lit && last.is_none_or(|last| last + 1 < now) {
        let popup = Popup::from_response(&r).kind(PopupKind::Tooltip);
        let popup = popup.id(r.id.with("keyboard tip"));
        let popup = popup.anchor(at).gap(BESIDE).width(wide);
        let popup = popup.align(top).align_alternatives(&bottom);
        popup.show(|ui| words(ui, wide));
    }
    r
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
    named_badge(ui, text, about.into(), None)
}

/// `badge`, by an `id` of its own where it is given one.
fn named_badge(ui: &mut Ui, text: &str, about: String, id: Option<Id>) -> Response {
    let badge = Palette::of(ui.ctx()).badge;
    let words = RichText::new(text).small().color(badge.text);
    let wide = super::widgets::text_width(ui, words.clone()) + 2.0 * f32::from(BADGE_PAD);
    super::rows::room_for(ui, wide.min(ui.max_rect().width()));
    let button = Button::new(words)
        .fill(badge.fill)
        .corner_radius(theme::form(ui.ctx()).radius);
    let add = |ui: &mut Ui| {
        ui.spacing_mut().button_padding = vec2(f32::from(BADGE_PAD), 1.0);
        ui.add(button)
    };
    let r = match id {
        Some(id) => super::focus::keep_as(ui, id, add),
        None => ui.scope(add).inner,
    };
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
/// with the same words. It goes by that name too: words before it in the
/// row take an id for each of their lines, which the window's width decides.
pub fn row_badge(ui: &mut Ui, text: &str, row: &str, about: impl Into<String>) -> Response {
    let name = format!("{text}, {row}");
    let id = ui.scope_id().with(&name);
    let r = named_badge(ui, text, about.into(), Some(id));
    super::said::named(r, &name)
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
