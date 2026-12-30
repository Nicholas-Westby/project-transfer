//! Bodies of sheets that show one long thing, such as a note or two copies
//! of a file: it gets the room the rest leaves and scrolls by itself, and
//! no other bar goes round it. The sheet's title and buttons stay in sight.

use super::dialogs::{body_area, sheet_body_over};
use super::{rows, scroll};
use egui::scroll_area::ScrollBarVisibility::AlwaysHidden;
use egui::{Id, Ui};
use std::hash::Hash;

/// The least of what is over a sheet's main part: a line and a half, so
/// that it looks cut.
const LEAST_OVER: f32 = 26.0;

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
    let out = scroll::show(ui, scroll::in_margin(area), |ui| add(ui, part));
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

/// A body whose main part is seen at once and doesn't scroll, such as two
/// pictures, under what is said of it. `main` is told how tall to make it:
/// all the room that is left, over buttons that are `foot` taller than one
/// line. Only a window that would leave it less than `least` scrolls the
/// body, and gives the main part as much as shows of that.
pub fn whole<R>(
    ui: &mut Ui,
    (least, foot): (f32, f32),
    over: impl FnOnce(&mut Ui),
    main: impl FnOnce(&mut Ui, f32) -> R,
) -> R {
    let room = body_area(ui).1 - foot;
    sheet_body_over(ui, foot, |ui| {
        let top = ui.cursor().top();
        over(ui);
        let left = (top + room - ui.cursor().top()).floor();
        let tall = if left < least { room.max(least) } else { left };
        main(ui, tall)
    })
}

/// A body whose main part scrolls by itself, such as a file's lines, under
/// what is said of it, called `name`. `main` is told how tall
/// to make it: all the room that is left, over buttons that are `foot` taller
/// than one line. Neither scrolls inside the other: in a window that would
/// leave the main part less than `least`, what is over it scrolls by itself,
/// as text does. Only one without room for half of that, as with very large
/// text, scrolls the body too.
pub fn split<R>(
    ui: &mut Ui,
    name: &str,
    (least, foot): (f32, f32),
    over: impl FnOnce(&mut Ui),
    main: impl FnOnce(&mut Ui, f32) -> R,
) -> R {
    split_down_to(ui, name, (least, least / 2.0, foot), over, main)
}

/// `split` whose main part can't do with half of its `least`: a window
/// without room for `bare` points of it scrolls the body too.
pub fn split_down_to<R>(
    ui: &mut Ui,
    name: &str,
    (least, bare, foot): (f32, f32, f32),
    over: impl FnOnce(&mut Ui),
    main: impl FnOnce(&mut Ui, f32) -> R,
) -> R {
    let (area, room) = body_area(ui);
    let room = room - foot;
    let most = (room - least).max(LEAST_OVER);
    if room - most < bare {
        let both = |ui: &mut Ui| {
            over(ui);
            main(ui, least)
        };
        let area = area.max_height(room).min_scrolled_height(room);
        return scroll::show(ui, scroll::in_margin(area), both).inner;
    }
    let bottom = ui.cursor().top() + room;
    let area = area.max_height(most).min_scrolled_height(most);
    let area = scroll::in_margin(area);
    scroll::text(ui, "over the main part", name, area, over);
    main(ui, (bottom - ui.cursor().top()).floor())
}
