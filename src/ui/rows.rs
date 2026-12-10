//! Rows that sit against the right edge. A row laid out from the right
//! makes its last control first, and Tab and screen readers go through
//! controls in the order they are made, so these lay out from the left,
//! pushed over by the room the row left free the frame before.

use egui::{Align, Id, InnerResponse, Layout, Ui, vec2};
use std::fmt::Debug;
use std::hash::Hash;

/// Lays `add` out left to right in a row `height` tall, its last control
/// against the right edge. `salt` tells the rows of one sheet or panel
/// apart. A row is measured the first time it is drawn, unseen.
pub fn at_right<R>(
    ui: &mut Ui,
    salt: impl Hash + Debug,
    height: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let id = Id::unique(("row at right", ui.layer_id(), salt));
    let known: Option<f32> = ui.data(|d| d.get_temp(id));
    let size = vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        match known {
            Some(wide) => ui.add_space((ui.available_width() - wide).max(0.0)),
            None => ui.set_invisible(),
        }
        let from = ui.cursor().left();
        let inner = add(ui);
        let wide = (ui.min_rect().right() - from).max(0.0);
        if known.is_none_or(|k| (k - wide).abs() > 0.01) {
            ui.data_mut(|d| d.insert_temp(id, wide));
            ui.ctx().request_repaint();
        }
        inner
    })
}
