//! Bodies of sheets that show one long thing, such as a note or two copies
//! of a file: it gets the room the rest leaves and scrolls by itself, and
//! no other bar goes round it. The sheet's title and buttons stay in sight.

use super::dialogs::body_area;
use super::{rows, scroll};
use egui::scroll_area::ScrollBarVisibility::AlwaysHidden;
use egui::{Id, Ui};
use std::hash::Hash;

/// A body with one part, such as a long text, that scrolls by itself
/// and takes all the room the others leave: `add` is told how tall to make
/// it. The others are measured as they are drawn, and a pass that finds
/// them changed is drawn again before anyone sees it, as rows are. Only a
/// window that would leave the part less than `least` scrolls the body too,
/// and gives the part `then`.
pub fn filled<R>(
    ui: &mut Ui,
    salt: impl Hash + std::fmt::Debug,
    (least, then): (f32, f32),
    add: impl FnOnce(&mut Ui, f32) -> R,
) -> R {
    let id = Id::unique(("sheet filled", salt));
    let (area, room) = body_area(ui);
    let others: Option<f32> = ui.data(|d| d.get_temp(id));
    // Whole points, so that all of it stays on the same pixels.
    let left = others.map(|others| (room - others).floor());
    let (part, area) = match left.filter(|left| *left >= least) {
        // All of it shows. A pass that is drawn again may have been too
        // tall, and scrolled to the control the keyboard came to: neither
        // that nor its bar is to be left in this one.
        Some(left) => {
            let still = area.vertical_scroll_offset(0.0);
            (left, still.scroll_bar_visibility(AlwaysHidden))
        }
        None => (then, area),
    };
    let out = scroll::show(ui, area, |ui| add(ui, part));
    let now = out.content_size.y - part;
    if others.is_none_or(|others| (others - now).abs() > 0.01) {
        ui.data_mut(|d| d.insert_temp(id, now));
        // A sheet is laid out unseen in the frame it opens, and drawn again.
        if ui.is_visible() {
            rows::again(ui.ctx(), "what is around a sheet's main part changed size");
        }
    }
    out.inner
}
