//! Two copies of a file side by side in the viewer, lined up line by line
//! and scrolled as one.

use super::file_panes::{Gutter, Line, Mark, ROW, content_width, draw_line, tint};
use super::scroll_pair::{self, Pair, half};
use super::theme::Palette;
use crate::viewer::rows::Row;
use crate::viewer::text::Text;
use egui::{ScrollArea, Ui, Vec2, scroll_area::ScrollBarVisibility};

/// How two copies and their scroll bars share the room there is for them.
/// It is worked out before they are drawn, so that what goes over them
/// lines up with them, and nothing moves once a bar turns out to be needed.
#[derive(Clone, Copy, PartialEq)]
pub struct Room {
    /// How tall all of it is.
    tall: f32,
    /// How wide the longest line of the two is.
    wide: f32,
    /// How tall all the lines are.
    lines: f32,
    /// How much a bar takes, with the gap before it.
    bar: f32,
    /// Whether the lines scroll sideways, and up and down.
    across: bool,
    down: bool,
}

impl Room {
    /// The room for `texts`, lined up in `rows` rows, in what is left of
    /// `ui`'s width and `tall` points of height.
    pub fn new(ui: &Ui, texts: [&Text; 2], rows: usize, tall: f32) -> Room {
        let widest = texts[0].widest.max(texts[1].widest);
        let mut room = Room {
            tall,
            wide: content_width(ui, widest) + Gutter::for_both(ui, texts).width,
            lines: rows as f32 * ROW,
            bar: ui.spacing().scroll.allocated_width(),
            across: false,
            down: false,
        };
        // Either bar takes room that can make the other one needed.
        for _ in 0..2 {
            room.down = room.lines > room.view();
            room.across = room.wide > half(ui.available_width() - room.beside());
        }
        room.down = room.lines > room.view();
        room
    }

    /// What is taken at the right of the two copies.
    pub fn beside(&self) -> f32 {
        if self.down { self.bar } else { 0.0 }
    }

    /// How tall the part of the lines is that shows.
    fn view(&self) -> f32 {
        self.tall - if self.across { self.bar } else { 0.0 }
    }

    /// How far down the lines scroll.
    pub fn end(&self) -> f32 {
        (self.lines - self.view()).max(0.0)
    }
}

/// Draws two copies side by side, called `names`, in `room`, lined up by
/// `rows` and scrolled to `offset`. `whose` says whose each copy is in a
/// line's words ("here", "on Desktop Swift Heron"). Returns the offset for
/// the next frame: where the user moved them.
pub fn side_by_side(
    ui: &mut Ui,
    texts: [&Text; 2],
    rows: &[Row],
    names: [&str; 2],
    whose: [&str; 2],
    offset: Vec2,
    room: &Room,
) -> Vec2 {
    let pal = Palette::of(ui.ctx());
    let gutter = Gutter::for_both(ui, texts);
    let pair = Pair {
        names,
        rows: (ROW, rows.len()),
        wide: room.wide,
    };
    let area = ScrollArea::new([room.across, room.down])
        .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible)
        .auto_shrink([false, false])
        .max_height(room.tall)
        // A sheet has the height it had last frame: this gives the lines
        // theirs at once.
        .min_scrolled_height(room.view())
        .scroll_offset(offset);
    ui.scope(|ui| {
        // Rows touch, so a run of tinted lines reads as one block.
        ui.spacing_mut().item_spacing.y = 0.0;
        scroll_pair::show(ui, "file panes", pair, area, |ui, i, range| {
            // To the edge of its copy, however short the lines are.
            let wide = ui.max_rect().width();
            for row in &rows[range] {
                let (this, other) = match i {
                    0 => (row.left, row.right),
                    _ => (row.right, row.left),
                };
                let fill = tint(&pal, row.differs, this.is_some());
                let line = this.map(|n| Line {
                    number: n + 1,
                    mark: Mark::of(*row, other.is_some()),
                    text: texts[i].line(n),
                });
                draw_line(ui, line, whose[i], &gutter, wide, fill);
            }
        })
    })
    .inner
}

#[cfg(test)]
#[path = "file_pair_tests.rs"]
mod tests;
