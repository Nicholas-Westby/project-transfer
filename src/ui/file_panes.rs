//! The lines of a copy in the viewer, and a pane of one copy alone
//! (`file_pair` has two). Only the rows in sight are drawn.

use super::file_line::{Gutter, Line, Mark, ROW, content_width, draw_line};
use crate::viewer::text::Text;
use egui::{ScrollArea, Ui, Vec2};

/// Draws one copy's lines, called `name`, `height` tall, scrolled to
/// `offset`; returns the offset for the next frame.
pub fn single(ui: &mut Ui, text: &Text, name: &str, offset: Vec2, height: f32) -> Vec2 {
    let gutter = Gutter::for_lines(ui, text.len());
    let width = content_width(ui, text.widest) + gutter.width;
    pane(ui, name, offset, height, text.len(), width, |ui, r| {
        let line = Line {
            number: r + 1,
            mark: Mark::Same,
            text: text.line(r),
            part: None,
        };
        draw_line(ui, Some(line), "", &gutter, width, None);
    })
}

/// One scrolling pane, called `name`, that lays out only the rows in
/// sight. The keys scroll it once it has the keyboard.
fn pane(
    ui: &mut Ui,
    name: &str,
    offset: Vec2,
    height: f32,
    rows: usize,
    width: f32,
    mut line: impl FnMut(&mut Ui, usize),
) -> Vec2 {
    ui.scope(|ui| {
        as_lines(ui);
        let area = ScrollArea::both()
            .auto_shrink([false, false])
            .max_height(height)
            // A sheet has the height it had last frame: this gives the
            // lines theirs at once.
            .min_scrolled_height(height)
            .scroll_offset(offset);
        super::scroll::text_rows(
            ui,
            ("file pane", name),
            name,
            area,
            (ROW, rows),
            |ui, range| {
                ui.set_min_width(width);
                for r in range {
                    line(ui, r);
                }
            },
        )
        .state
        .clamped_offset()
    })
    .inner
}

/// Has `ui` show lines of a copy: they touch, so that a run of tinted ones
/// reads as one block, and none fades at the edge, where the numbers are.
pub(super) fn as_lines(ui: &mut Ui) {
    let s = ui.spacing_mut();
    s.item_spacing.y = 0.0;
    s.scroll.fade.strength = 0.0;
}

#[cfg(test)]
#[path = "file_panes_tests.rs"]
pub(super) mod tests;
