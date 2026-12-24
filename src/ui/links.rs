//! Text buttons without a frame, for actions that read as links: Edit,
//! Sort, Check now. Each gets a backdrop under the pointer, while pressed
//! and while focused, drawn behind it rather than as a frame so its text
//! keeps lining up with the text around it. The backdrop is as high as the
//! link's row, which is a framed button's height, and reaches `REACH` past
//! the text: a link stands at the end of a row, where a wider one would lie
//! over the edge of its box or over a scroll bar. What sits beside a link
//! keeps `gap` from it.

use super::focus;
use super::theme::{self, Palette};
use super::tips::Tips as _;
use egui::{Button, Color32, Rect, Response, RichText, Role, Ui, Vec2, WidgetInfo};

/// How far a link's backdrop reaches past its text on either side. What a
/// link can stand at the end of has more room than that: a box's margin,
/// and what is between a text and its scroll bar (`scroll`).
pub const REACH: f32 = 6.0;

/// How wide the backdrop of a symbol is.
const ICON: f32 = 28.0;

/// A frameless text button for secondary row actions.
pub fn quiet(ui: &mut Ui, text: &str, color: Option<Color32>) -> Response {
    let pal = Palette::of(ui.ctx());
    let text = RichText::new(text).color(color.unwrap_or(pal.muted()));
    frameless(ui, Button::new(text))
}

/// Adds a frameless button with a backdrop as high as a framed button.
pub fn frameless(ui: &mut Ui, button: Button) -> Response {
    frameless_if(ui, true, button)
}

/// `frameless`, greyed out unless `enabled`. Added straight to `ui`, so a
/// wrapping row can still move it to the next line.
pub fn frameless_if(ui: &mut Ui, enabled: bool, button: Button) -> Response {
    backdropped(ui, enabled, button, |r| r.expand2(Vec2::new(REACH, 0.0)))
}

/// A frameless symbol, such as ↻ or ☆, with a backdrop about as wide as it
/// is high: a button's box would be wide and flat around one character.
pub fn frameless_icon_if(ui: &mut Ui, enabled: bool, button: Button) -> Response {
    backdropped(ui, enabled, button, |r| {
        let size = Vec2::new(r.width().max(ICON), r.height());
        Rect::from_center_size(r.center(), size)
    })
}

/// How far a link sits from its neighbours: a framed button's padding and a
/// little more, which leaves 4 points between the backdrops of two links.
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
    let at = area(r.rect);
    focus::note(ui, r.id, at);
    let lit = r.hovered() || r.has_focus() || r.is_pointer_button_down_on();
    if r.enabled() && lit {
        let w = &ui.visuals().widgets;
        let fill = match r.is_pointer_button_down_on() {
            true => w.active.weak_bg_fill,
            false => w.hovered.weak_bg_fill,
        };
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
