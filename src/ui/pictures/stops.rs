//! The places where two pictures differ, one after the other, for as long as
//! the pictures are too large for all of them to be in sight.

use super::{actual, slider};
use crate::ui::theme::Palette;
use crate::ui::tips::Tips as _;
use crate::ui::{focus, held, rows, said, widgets};
use egui::{Align2, Button, Id, Sense, TextStyle, Ui, Vec2, vec2};

/// The buttons, by their names and signs.
const BUTTONS: [(&str, &str); 2] = [("Previous difference", "‹"), ("Next difference", "›")];
const BUTTON: Vec2 = vec2(28.0, 24.0);

/// The place its user went to last in the opening it is of.
#[derive(Clone, Copy)]
struct At {
    opened: u64,
    n: usize,
}

fn key() -> Id {
    Id::unique("the place where two pictures differ that shows")
}

/// The number of that place: the first one to begin with.
pub(super) fn at(ui: &Ui, opened: u64) -> usize {
    let at: Option<At> = ui.data(|d| d.get_temp(key()));
    at.filter(|at| at.opened == opened).map_or(0, |at| at.n)
}

fn count(n: usize, all: usize) -> String {
    format!("{n} of {all}")
}

/// About how wide `show` is with so many places.
pub(super) fn wide(ui: &Ui, all: usize) -> f32 {
    let gap = ui.spacing().item_spacing.x;
    2.0 * (BUTTON.x + gap) + widgets::text_width(ui, count(all, all)) + gap
}

/// The buttons that go to the place before and to the next one of `all`, and
/// which of them it is.
pub(super) fn show(ui: &mut Ui, opened: u64, all: usize) {
    let now = at(ui, opened);
    // They mean nothing in pieces.
    rows::room_for(ui, wide(ui, all));
    let beside = [now.checked_sub(1), Some(now + 1).filter(|n| *n < all)];
    for ((name, sign), to) in BUTTONS.into_iter().zip(beside) {
        let button = Button::new(sign).min_size(BUTTON);
        let r = focus::keep(ui, name, |ui| held::button(ui, to.is_some(), button));
        let r = said::named(r.tip(name), name);
        if let Some(n) = to.filter(|_| r.clicked()) {
            ui.data_mut(|d| d.insert_temp(key(), At { opened, n }));
            // The window goes there, wherever its user moved it, and the
            // line between the two with it.
            actual::forget(ui);
            slider::forget(ui);
        }
    }
    // As wide for each of them, so that nothing beside it moves.
    let long = widgets::text_width(ui, count(all, all));
    let size = vec2(long, ui.text_style_height(&TextStyle::Body));
    let (rect, r) = ui.allocate_exact_size(size, Sense::hover());
    let font = TextStyle::Body.resolve(ui.style());
    let ink = Palette::of(ui.ctx()).ink;
    let text = count(now + 1, all);
    ui.painter()
        .text(rect.left_center(), Align2::LEFT_CENTER, &text, font, ink);
    said::label(&r, &format!("Difference {text}"));
    said::polite(ui, &r);
}
