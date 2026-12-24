//! Window controls in the session bar. macOS can draw its own buttons on
//! top of the app, preserving the system's zoom and full-screen gestures.

use super::{theme::Palette, widgets};
use egui::{
    Context, CursorIcon, Id, Rect, ResizeDirection, Response, Sense, Ui, ViewportCommand as Window,
};

/// Where the bar and the window's buttons on it were last drawn, and what
/// each button does. A sheet's backdrop covers them (`under_sheet`).
#[derive(Clone, Default)]
struct Chrome {
    bar: Option<Rect>,
    buttons: Vec<(Rect, Window)>,
    /// `draw_buttons` was called.
    own: bool,
}

fn chrome<R>(ctx: &Context, f: impl FnOnce(&mut Chrome) -> R) -> R {
    ctx.data_mut(|d| f(d.get_temp_mut_or_default::<Chrome>(Id::NULL)))
}

/// Has the app draw the window's buttons on macOS too, as it does on
/// Windows and Linux: for tests, and for the README's picture, which is
/// then the same on every computer.
pub fn draw_buttons(ctx: &Context) {
    chrome(ctx, |c| c.own = true);
}

/// Whether the system draws the window's buttons, at the bar's left end.
pub(super) fn has_buttons(ctx: &Context) -> bool {
    cfg!(target_os = "macos") && !chrome(ctx, |c| c.own)
}

fn maximized(ctx: &Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

pub(super) fn controls(ui: &mut Ui) {
    if has_buttons(ui.ctx()) {
        return;
    }
    ui.add_space(6.0);
    ui.separator();
    let minimize = widgets::icon_button(ui, "−", "Minimize window");
    let full = maximized(ui.ctx());
    let name = if full {
        "Restore window"
    } else {
        "Maximize window"
    };
    let fill = widgets::icon_button(ui, "", name);
    draw_windows(ui, fill.rect, full);
    let close = widgets::icon_button(ui, "×", "Close window");
    let buttons = [
        (minimize, Window::Minimized(true)),
        (fill, Window::Maximized(!full)),
        (close, Window::Close),
    ];
    for (button, does) in &buttons {
        if button.clicked() {
            ui.ctx().send_viewport_cmd(does.clone());
        }
    }
    // Not from the unseen pass that measures the bar's end.
    if ui.is_visible() {
        let drawn = buttons.map(|(button, does)| (button.rect, does));
        chrome(ui.ctx(), |c| c.buttons = drawn.to_vec());
    }
}

/// How much of the window's right end its own buttons take: nothing on
/// macOS, which draws them itself, at the other end.
pub(super) fn controls_take(ctx: &Context) -> f32 {
    let first = chrome(ctx, |c| c.buttons.first().map(|(rect, _)| rect.left()));
    first.map_or(0.0, |left| ctx.content_rect().right() - left)
}

/// Notes where the bar is, once it is drawn.
pub(super) fn bar(ctx: &Context, rect: Rect) {
    chrome(ctx, |c| c.bar = Some(rect));
}

/// What the bar does for the window goes on while a sheet is open, as the
/// system's own title bar would: moving the window, the double click and
/// the buttons at its end. The sheet's backdrop `r` lies over the bar and
/// takes the pointer there, so nothing else on the bar answers. Returns
/// whether a click was on the bar, which is then none beside the sheet.
pub(super) fn under_sheet(ctx: &Context, r: &Response) -> bool {
    let chrome = chrome(ctx, |c| c.clone());
    // A drag starts where it was pressed, which the pointer has left by then.
    let pressed = ctx.input(|i| i.pointer.press_origin());
    let on_bar = |pos: &egui::Pos2| chrome.bar.is_some_and(|bar| bar.contains(*pos));
    let Some(pos) = pressed.or(r.interact_pointer_pos()).filter(on_bar) else {
        return false;
    };
    match chrome.buttons.iter().find(|(rect, _)| rect.contains(pos)) {
        Some((_, does)) if r.clicked() => ctx.send_viewport_cmd(does.clone()),
        Some(_) => {}
        None => moves(ctx, r),
    }
    r.clicked()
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
    // Click-only on Linux prevents a button over the bar from passing a
    // drag through to it.
    let sense = if cfg!(target_os = "linux") {
        Sense::CLICK
    } else {
        Sense::CLICK | Sense::DRAG
    };
    let r = ui.interact(rect, Id::unique("window drag"), sense);
    moves(ui.ctx(), &r);
}

/// Moves the window as `r` is dragged, and fills the screen with it or
/// brings it back on a double click.
fn moves(ctx: &Context, r: &Response) {
    // On Linux give the compositor the press immediately. Waiting for
    // egui's drag threshold can miss the native grab.
    let start = if cfg!(target_os = "linux") {
        r.is_pointer_button_down_on() && ctx.input(|i| i.pointer.primary_pressed())
    } else {
        r.drag_started_by(egui::PointerButton::Primary)
    };
    if r.double_clicked() {
        ctx.send_viewport_cmd(Window::Maximized(!maximized(ctx)));
    } else if start {
        ctx.send_viewport_cmd(Window::StartDrag);
    }
}

pub(super) fn edges(ui: &Ui) {
    if cfg!(target_os = "macos")
        || maximized(ui.ctx())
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
