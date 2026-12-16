//! Window controls in the session bar. macOS can draw its own buttons on
//! top of the app, preserving the system's zoom and full-screen gestures.

use super::{theme::Palette, widgets};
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
    let name = if full {
        "Restore window"
    } else {
        "Maximize window"
    };
    let button = widgets::icon_button(ui, "", name);
    draw_windows(ui, button.rect, full);
    if button.clicked() {
        ui.ctx().send_viewport_cmd(Window::Maximized(!full));
    }
    if widgets::icon_button(ui, "×", "Close window").clicked() {
        ui.ctx().send_viewport_cmd(Window::Close);
    }
}

/// The overlapping-squares glyph is missing from common Windows fonts.
fn draw_windows(ui: &Ui, rect: Rect, stacked: bool) {
    use egui::{Stroke, StrokeKind, Vec2, vec2};
    let stroke = Stroke::new(1.2, Palette::of(ui.ctx()).ink);
    let mut front = Rect::from_center_size(rect.center(), Vec2::splat(12.0));
    if stacked {
        front.max.x -= 3.0;
        front.min.y += 3.0;
        let back = front.translate(vec2(3.0, -3.0));
        ui.painter().line(
            vec![
                back.left_top() + vec2(0.0, 3.0),
                back.left_top(),
                back.right_top(),
                back.right_bottom(),
                back.right_bottom() - vec2(3.0, 0.0),
            ],
            stroke,
        );
    }
    ui.painter()
        .rect_stroke(front, 0, stroke, StrokeKind::Middle);
}

/// Register before the bar's widgets so only unused space moves the window.
pub(super) fn drag(ui: &Ui, rect: Rect) {
    // On Linux give the compositor the press immediately. Waiting for
    // egui's drag threshold can miss the native grab. Click-only also
    // prevents a button over the bar from passing a drag through to it.
    let linux = cfg!(target_os = "linux");
    let sense = if linux {
        Sense::CLICK
    } else {
        Sense::CLICK | Sense::DRAG
    };
    let r = ui.interact(rect, Id::unique("window drag"), sense);
    let start = if linux {
        r.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed())
    } else {
        r.drag_started_by(egui::PointerButton::Primary)
    };
    if r.double_clicked() {
        ui.ctx()
            .send_viewport_cmd(Window::Maximized(!maximized(ui)));
    } else if start {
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
    let x = (pos.x < rect.left() + edge, pos.x >= rect.right() - edge);
    let y = (pos.y < rect.top() + edge, pos.y >= rect.bottom() - edge);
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
