//! Text buttons without a frame, for actions that read as links: Edit,
//! Sort, Check now. Each gets a backdrop under the pointer, while pressed
//! and while focused, drawn behind it rather than as a frame so its text
//! keeps lining up with the text around it. The backdrop is the box a
//! framed button with the same text has, so highlights look alike across
//! the app; what sits beside a link keeps `gap` from it to stay clear.

use super::focus;
use super::theme::{self, Palette};
use super::tips::Tips as _;
use egui::{Button, Color32, Rect, Response, RichText, Role, TextStyle, Ui, Vec2, WidgetInfo};

/// A frameless text button for secondary row actions.
pub fn quiet(ui: &mut Ui, text: &str, color: Option<Color32>) -> Response {
    let pal = Palette::of(ui.ctx());
    let text = RichText::new(text).color(color.unwrap_or(pal.muted()));
    frameless(ui, Button::new(text))
}

/// Adds a frameless button with a backdrop as big as a framed button's box.
pub fn frameless(ui: &mut Ui, button: Button) -> Response {
    frameless_if(ui, true, button)
}

/// `frameless`, greyed out unless `enabled`. Added straight to `ui`, so a
/// wrapping row can still move it to the next line.
pub fn frameless_if(ui: &mut Ui, enabled: bool, button: Button) -> Response {
    let pad = ui.spacing().button_padding;
    let tall = ui.text_style_height(&TextStyle::Button) + 2.0 * pad.y;
    backdropped(ui, enabled, button, |r| {
        let size = Vec2::new(r.width() + 2.0 * pad.x, r.height().max(tall));
        Rect::from_center_size(r.center(), size)
    })
}

/// A frameless symbol, such as ↻ or ☆. A button's box would be wide and
/// flat around one character, so its backdrop stays close around it.
pub fn frameless_icon_if(ui: &mut Ui, enabled: bool, button: Button) -> Response {
    backdropped(ui, enabled, button, |r| r.expand2(Vec2::new(5.0, 2.0)))
}

/// How far a link sits from its neighbours: its backdrop reaches the
/// button padding past its text and should stop short of theirs.
pub fn gap(ui: &Ui) -> f32 {
    ui.spacing().button_padding.x + 4.0
}

/// Widens the usual space between a link and the text beside it to `gap`.
/// Where a line that wraps has no room for that, the link goes on to the
/// next one, and a gap past the edge would widen all that comes after.
pub fn room(ui: &mut Ui) {
    let more = (gap(ui) - ui.spacing().item_spacing.x).max(0.0);
    if !ui.layout().main_wrap() || ui.available_size_before_wrap().x >= more {
        ui.add_space(more);
    }
}

fn backdropped(
    ui: &mut Ui,
    enabled: bool,
    button: Button,
    area: impl FnOnce(Rect) -> Rect,
) -> Response {
    let backdrop = ui.painter().add(egui::Shape::Noop);
    let r = ui.add_enabled(enabled, button.frame(false));
    let lit = r.hovered() || r.has_focus() || r.is_pointer_button_down_on();
    if r.enabled() && lit {
        let w = &ui.visuals().widgets;
        let fill = match r.is_pointer_button_down_on() {
            true => w.active.weak_bg_fill,
            false => w.hovered.weak_bg_fill,
        };
        let at = area(r.rect);
        ui.painter().set(
            backdrop,
            egui::epaint::RectShape::filled(at, theme::form(ui.ctx()).radius, fill),
        );
        // The fill alone is too faint to say where the keyboard is.
        focus::ring(ui, &r, at);
    }
    r
}

/// An icon-only button that still reads as `label` to screen readers.
pub fn icon_button(ui: &mut Ui, icon: &str, label: &str) -> Response {
    let pal = Palette::of(ui.ctx());
    let r = frameless_icon_if(
        ui,
        true,
        // 24 points at least, so a finger or a shaky hand meets the one
        // meant and not the one beside it.
        Button::new(RichText::new(icon).size(17.0).color(pal.ink)).min_size(Vec2::splat(24.0)),
    )
    .tip(label);
    let label = label.to_string();
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
    r
}

#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;
