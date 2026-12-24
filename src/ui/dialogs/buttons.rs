//! The row of buttons at a sheet's foot.

use crate::ui::theme::{self, Palette};
use crate::ui::{rows, widgets};
use egui::{Response, Ui, UiBuilder};

/// The space above a sheet's buttons.
pub(super) const ROW_GAP: f32 = 12.0;

pub(super) fn right_row_height(ui: &Ui) -> f32 {
    ui.spacing().interact_size.y + 4.0
}

/// Where a sheet's buttons go. egui makes a control's id by counting what
/// is drawn before it, so a body that comes to hold more would take the
/// keyboard off Close: these are counted by themselves.
fn foot<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let id = ui.scope_id().with("a sheet's buttons");
    ui.scope_builder(UiBuilder::new().scope_id(id), add).inner
}

/// A one-line row of buttons on the right edge, made left to right. Its
/// height is fixed, so a sheet that remembers a larger size never pushes
/// the buttons down.
pub fn right_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let tall = right_row_height(ui);
    foot(ui, |ui| rows::at_right(ui, "buttons", tall, add))
}

/// Cancel on the left of the confirm button, both on the right edge.
/// Cancel is made first, so it is where the keyboard starts in a sheet
/// that asks before something risky. Returns Some(true) for confirm,
/// Some(false) for cancel.
pub fn button_row(
    ui: &mut Ui,
    confirm_label: &str,
    destructive: bool,
    enabled: bool,
) -> Option<bool> {
    let fill = fill_of(ui, destructive);
    let room = ui.available_width();
    ui.add_space(ROW_GAP);
    let row = right_row(ui, |ui| buttons(ui, room, enabled, confirm_label, fill));
    answer(row.inner)
}

/// The two buttons of `button_row`, with `left` at the other end of their
/// row, such as the way to a tour of the sheet.
pub(in crate::ui) fn button_pair_beside(
    ui: &mut Ui,
    confirm_label: &str,
    destructive: bool,
    enabled: bool,
    left: impl FnOnce(&mut Ui),
) -> [Response; 2] {
    let fill = fill_of(ui, destructive);
    let room = ui.available_width();
    ui.add_space(ROW_GAP);
    status_row(ui, left, |ui| {
        buttons(ui, room, enabled, confirm_label, fill)
    })
}

fn fill_of(ui: &Ui, destructive: bool) -> theme::Paint {
    let pal = Palette::of(ui.ctx());
    if destructive { pal.danger } else { pal.primary }
}

/// Keep a short status beside Save, in sight even when its form scrolls.
pub(in crate::ui) fn save_row(
    ui: &mut Ui,
    save: &str,
    enabled: bool,
    status: impl FnOnce(&mut Ui),
) -> Option<bool> {
    answer(button_pair_beside(ui, save, false, enabled, status))
}

/// `right_row` with a short status on its left. There it is in sight
/// wherever the body is scrolled to, and moves nothing as it comes and goes.
pub(in crate::ui) fn status_row<R>(
    ui: &mut Ui,
    status: impl FnOnce(&mut Ui),
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let row = rows::Ends::new(ui, "buttons").height(right_row_height(ui));
    foot(ui, |ui| row.truncate().show(ui, status, add).1)
}

/// Cancel and the confirm button, in a row with `room` for them. A label
/// that names a computer can be longer than that in a narrow window.
fn buttons(
    ui: &mut Ui,
    room: f32,
    enabled: bool,
    label: &str,
    fill: theme::Paint,
) -> [Response; 2] {
    let cancel = ui.button("Cancel");
    let left = room - cancel.rect.width() - ui.spacing().item_spacing.x;
    [cancel, widgets::filled_in(ui, left, enabled, label, fill)]
}

pub(in crate::ui) fn answer([cancel, confirm]: [Response; 2]) -> Option<bool> {
    let clicked = cancel.clicked().then_some(false);
    clicked.or(confirm.clicked().then_some(true))
}
