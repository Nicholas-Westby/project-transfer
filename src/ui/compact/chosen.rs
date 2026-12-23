//! A name chosen near the bottom of the window: the list moves until its
//! row shows, and for a moment the row's buttons, which come under the
//! pointer, take no click. Choosing a name never runs anything.

use crate::ui::output_reveal::Panel;
use crate::ui::second_click::FirstClick;
use egui::style::ScrollAnimation;
use egui::{Id, Rect, Response, Ui};

/// How many passes bring a row into view: what is in it may settle its
/// size in the first of them.
const PASSES: u8 = 2;

/// The name chosen last, until its row shows and takes clicks.
pub(in crate::ui) struct Chosen {
    panel: Panel,
    passes: u8,
    /// What chose it, if it was the pointer.
    click: Option<FirstClick>,
}

impl Chosen {
    /// `r` is the name of `panel`, whose row opens now.
    pub fn new(panel: Panel, r: &Response) -> Chosen {
        Chosen {
            panel,
            passes: PASSES,
            click: FirstClick::on(r),
        }
    }

    pub fn is(&self, panel: Panel) -> bool {
        self.panel == panel
    }

    /// After each time the row was drawn, at `row` under its name at
    /// `name`. Returns whether that was the last of it.
    pub fn settle(&mut self, ui: &Ui, id: Id, name: Rect, row: Rect) -> bool {
        let both = name.union(row);
        // A pass that is to be drawn again has not found the row's size.
        if self.passes > 0 && !ui.ctx().will_discard() {
            self.passes -= 1;
            // Down the page only, and never past the name where the row is
            // taller than the window.
            let to = Rect::from_x_y_ranges(ui.clip_rect().x_range(), both.y_range());
            ui.scroll_to_rect_animation(to, None, ScrollAnimation::none());
            ui.ctx().request_repaint();
        }
        let under = both.with_min_y(name.bottom());
        if self.click.is_some_and(|c| c.cover(ui, id, under)) {
            self.click = None;
        }
        self.passes == 0 && self.click.is_none()
    }
}
