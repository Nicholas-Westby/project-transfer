//! A click that moves the page: the pointer stays where it is, so buttons
//! come under it that it never went to. For a moment a click there lands
//! on nothing, as it may be the second one of a double click.

use egui::{Id, PointerButton, Pos2, Rect, Response, Sense, Ui};
use std::time::Duration;

/// For how many seconds a click may be the second of a double click, and
/// how far the pointer goes in them once it is after something else.
const TWICE: f64 = 1.0;
const STILL: f32 = 12.0;

/// Where and when the pointer clicked what moved the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FirstClick {
    at: Pos2,
    when: f64,
}

impl FirstClick {
    /// The click on `r`, unless a key or a screen reader made it.
    pub fn on(r: &Response) -> Option<FirstClick> {
        let click = r.ctx.input(|i| {
            let at = i.pointer.interact_pos()?;
            Some(FirstClick { at, when: i.time })
        });
        click.filter(|_| r.clicked_by(PointerButton::Primary))
    }

    /// Where the pointer is as the page moves by itself. A click that is on
    /// its way was meant for what was there before, and lands on nothing too.
    pub fn at_pointer(ui: &Ui) -> Option<FirstClick> {
        ui.input(|i| {
            let at = i.pointer.latest_pos()?;
            Some(FirstClick { at, when: i.time })
        })
    }

    /// Covers `rect`, once all in it is drawn, for as long as a click may
    /// still be the second one. Returns whether that is over.
    pub fn cover(&self, ui: &Ui, id: Id, rect: Rect) -> bool {
        let (now, pointer) = ui.input(|i| (i.time, i.pointer.latest_pos()));
        let still = pointer.is_some_and(|p| p.distance(self.at) <= STILL);
        let left = self.when + TWICE - now;
        if !still || left <= 0.0 {
            return true;
        }
        // For the pointer alone: a key goes to what has the keyboard. Gone
        // in a frame of its own, or it would still be there for the first
        // click after.
        ui.interact(rect, id, Sense::CLICK);
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(left));
        false
    }
}
