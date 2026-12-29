//! A button that turns itself off for what it started, such as Run while
//! the command runs. egui takes the keyboard off a control drawn off, so
//! a person who pressed it would be left on nothing: while it has the
//! keyboard, it keeps it, looks off, is said to be off and does nothing.

use egui::{Button, Response, Sense, Ui};

/// `button`, on or off as `on` says.
pub(super) fn button(ui: &mut Ui, on: bool, button: Button<'_>) -> Response {
    if on {
        return ui.add(button);
    }
    let id = ui.next_auto_id();
    if !ui.memory(|m| m.has_focus(id)) {
        return ui.add_enabled(false, button);
    }
    // As `Ui::disable` draws it, for this one control.
    let opacity = ui.opacity();
    ui.multiply_opacity(ui.visuals().disabled_alpha());
    let r = ui.add(button.sense(Sense::focusable_noninteractive()));
    ui.set_opacity(opacity);
    // egui rings only what can be pressed.
    super::focus::ring(ui, &r, r.rect);
    ui.ctx().accesskit_node_builder(r.id, |n| n.set_disabled());
    r
}

/// Whether `r` is a button `button` keeps the keyboard on while off.
pub(super) fn holds(r: &Response) -> bool {
    r.enabled() && r.sense.is_focusable() && !r.sense.senses_click()
}
