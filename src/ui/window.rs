//! Window controls in the session bar. macOS can draw its own buttons on
//! top of the app, preserving the system's zoom and full-screen gestures.

use super::widgets;
use egui::{CursorIcon, Id, Rect, ResizeDirection, Sense, Ui, ViewportCommand as Window};

fn maximized(ui: &Ui) -> bool {
    ui.input(|i| i.viewport().maximized.unwrap_or(false))
}

pub(super) fn controls(ui: &mut Ui) {
    if cfg!(target_os = "macos") {
        return;
    }
    ui.add_space(6.0);
    ui.separator();
    if widgets::icon_button(ui, "−", "Minimize window").clicked() {
        ui.ctx().send_viewport_cmd(Window::Minimized(true));
    }
    let full = maximized(ui);
    let (icon, name) = if full {
        ("❐", "Restore window")
    } else {
        ("□", "Maximize window")
    };
    if widgets::icon_button(ui, icon, name).clicked() {
        ui.ctx().send_viewport_cmd(Window::Maximized(!full));
    }
    if widgets::icon_button(ui, "×", "Close window").clicked() {
        ui.ctx().send_viewport_cmd(Window::Close);
    }
}

/// Register before the bar's widgets so only unused space moves the window.
pub(super) fn drag(ui: &Ui, rect: Rect) {
    let r = ui.interact(rect, Id::unique("window drag"), Sense::CLICK | Sense::DRAG);
    if r.double_clicked() {
        ui.ctx()
            .send_viewport_cmd(Window::Maximized(!maximized(ui)));
    } else if r.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(Window::StartDrag);
    }
}

pub(super) fn edges(ui: &Ui) {
    if cfg!(target_os = "macos")
        || maximized(ui)
        || ui.input(|i| i.viewport().fullscreen == Some(true))
    {
        return;
    }
    let Some(pos) = ui.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let rect = ui.ctx().viewport_rect();
    let edge = 5.0 / ui.ctx().zoom_factor();
    let x = (pos.x < rect.left() + edge, pos.x > rect.right() - edge);
    let y = (pos.y < rect.top() + edge, pos.y > rect.bottom() - edge);
    use ResizeDirection::*;
    let (dir, icon) = match (x.0, x.1, y.0, y.1) {
        (true, _, true, _) => (NorthWest, CursorIcon::ResizeNwSe),
        (true, _, _, true) => (SouthWest, CursorIcon::ResizeNeSw),
        (_, true, true, _) => (NorthEast, CursorIcon::ResizeNeSw),
        (_, true, _, true) => (SouthEast, CursorIcon::ResizeNwSe),
        (true, ..) => (West, CursorIcon::ResizeHorizontal),
        (_, true, ..) => (East, CursorIcon::ResizeHorizontal),
        (_, _, true, _) => (North, CursorIcon::ResizeVertical),
        (_, _, _, true) => (South, CursorIcon::ResizeVertical),
        _ => return,
    };
    ui.ctx().set_cursor_icon(icon);
    if ui.input(|i| i.pointer.primary_pressed()) {
        ui.ctx().send_viewport_cmd(Window::BeginResize(dir));
    }
}
