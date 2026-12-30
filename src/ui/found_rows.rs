//! The rows under a field that finds things as they are typed. The keyboard
//! stays in the field, and one of the rows is lit: the one that Enter
//! takes. The arrows move it on, and so does a pointer that moves.

use super::marks;
use super::theme::Palette;
use super::widgets::text_width;
use egui::text::LayoutJob;
use egui::{Align, Atom, FontSelection, Key, Layout, Modifiers, Response, RichText, Ui, Vec2};

/// Which row is lit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lit {
    pub at: usize,
    /// The wheel turned in the frame before.
    rolled: bool,
}

/// How far the arrows go in this frame. Asked for before the field is
/// drawn, which would move its cursor by them.
pub fn arrows(ui: &Ui) -> isize {
    ui.input_mut(|i| {
        let down = i.consume_key(Modifiers::NONE, Key::ArrowDown);
        let up = i.consume_key(Modifiers::NONE, Key::ArrowUp);
        isize::from(down) - isize::from(up)
    })
}

impl Lit {
    /// Whether the row under the pointer is to be the lit one. The pointer
    /// chooses by moving, not by where it was left. So does the wheel,
    /// which moves the list under it: else Enter would take a row out of
    /// sight. The list is where the wheel left it one frame later. `follow`
    /// says that the list moves to the lit row in this one.
    pub fn pointed(&mut self, ui: &Ui, follow: bool) -> bool {
        let (points, rolls) = ui.input(|i| {
            let none = Vec2::ZERO;
            (i.pointer.delta() != none, i.smooth_scroll_delta() != none)
        });
        let rolled = std::mem::replace(&mut self.rolled, rolls) || rolls;
        if rolls {
            ui.ctx().request_repaint();
        }
        points || (rolled && !follow)
    }
}

/// A row that says `title`, with `detail` in small letters at its end, or
/// under it where a long one would leave the title no room.
pub fn row(ui: &mut Ui, lit: bool, title: impl Into<RichText>, detail: &str) -> Response {
    if !lit {
        // A second lit row, under a pointer at rest, would read as the one
        // that Enter takes too.
        let looks = &mut ui.visuals_mut().widgets;
        looks.hovered = looks.inactive;
    }
    let title = title.into();
    let muted = Palette::of(ui.ctx()).muted();
    // As wide as what it is in, with what it is at the right.
    ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
        if detail.is_empty() {
            return marks::choice(ui, lit, (title, Atom::grow()));
        }
        let detail = RichText::new(detail).small().color(muted);
        let gaps = 2.0 * (ui.spacing().button_padding.x + ui.spacing().item_spacing.x);
        let needs = text_width(ui, title.clone()) + text_width(ui, detail.clone()) + gaps;
        if needs <= ui.available_width() {
            return marks::choice(ui, lit, (title, Atom::grow(), detail));
        }
        let mut both = LayoutJob::default();
        let font = FontSelection::Default;
        title.append_to(&mut both, ui.style(), font.clone(), Align::Min);
        both.append("\n", 0.0, Default::default());
        detail.append_to(&mut both, ui.style(), font, Align::Min);
        marks::choice(ui, lit, (both, Atom::grow()))
    })
    .inner
}
