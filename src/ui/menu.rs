//! Menus that open under a button. egui's own menu style pads items 2
//! points across and none up and down, so a highlighted item's text sits
//! crowded in a box the row height makes tall, unlike every other button,
//! which gets the theme's button padding. These keep that padding, and
//! clippy.toml turns away egui's ready-made menus.

use super::widgets;
use egui::containers::menu::menu_style;
use egui::{Frame, Margin, Popup, Response, Style, Ui};

/// A menu under `button`, its items padded as buttons are everywhere else,
/// with egui's menu look: items without an outline but for the one the
/// keyboard is on, and no fill until pointed at or chosen.
#[allow(clippy::disallowed_methods)] // Where every menu is made.
pub fn under<'a>(button: &Response) -> Popup<'a> {
    Popup::menu(button).style(|style: &mut Style| {
        let padding = style.spacing.button_padding;
        let ring = style.visuals.widgets.active.bg_stroke;
        menu_style(style);
        style.spacing.button_padding = padding;
        // egui's menus take the outline off every state, focus included,
        // which leaves a chosen item looking the same with the keyboard on it.
        style.visuals.widgets.active.bg_stroke = ring;
    })
}

/// Small muted text in a menu, starting where its items' text starts.
pub fn note(ui: &mut Ui, text: &str) {
    let x = ui.spacing().button_padding.x.round() as i8;
    Frame::new()
        .inner_margin(Margin::symmetric(x, 0))
        .show(ui, |ui| widgets::small_muted(ui, text));
}

#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
