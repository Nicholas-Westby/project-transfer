//! Two copies of a file side by side in the viewer, lined up line by line
//! and scrolled as one.

use super::file_layout::{Key, Layout, Lines, Piece};
use super::file_line::{Cell, Gutter, Line, Mark, ROW, draw_cell, tint};
use super::file_marks::marks;
use super::file_place::Place;
use super::file_room::Room;
use super::file_strip::{self, Strip, To};
use super::scroll_pair::{self, Pair};
use super::theme::Palette;
use super::{file_fold, focus};
use egui::{Rect, ScrollArea, Stroke, StrokeKind, Ui, scroll_area::ScrollBarVisibility};

/// Two copies of a file, lined up.
#[derive(Clone, Copy)]
pub struct Two<'a> {
    pub lines: Lines<'a>,
    pub names: [&'a str; 2],
    /// Whose each is in a line's words: "here", "on Desktop Swift Heron".
    pub whose: [&'a str; 2],
    /// The one on the right came after the other: a line that only the left
    /// one has was removed.
    pub in_order: bool,
    /// Which opening of the viewer they are in.
    pub opened: u64,
    /// Long lines go on in the next row, instead of out of sight.
    pub wrap: bool,
}

/// What a frame of two copies came to.
pub struct Went {
    /// Where the copies go from here.
    pub place: Place,
    /// The stretch to open, or to shut.
    pub fold: Option<Key>,
}

/// Draws two copies side by side in `room`, laid out as `layout` and scrolled
/// to `place`, with the strip that shows where they differ if they scroll.
pub fn side_by_side(
    ui: &mut Ui,
    two: &Two<'_>,
    mut place: Place,
    room: &Room,
    layout: &Layout,
) -> Went {
    let full = ui.available_rect_before_wrap();
    let strip = (room.down && room.strip > 0.0).then(|| Strip {
        pieces: &layout.pieces,
        runs: &layout.runs,
        at: file_strip::within(full, room.view()),
    });
    // Asked first, so that the lines follow the pointer in this frame.
    match strip.and_then(|s| s.moved(ui, place.offset.y)) {
        Some(To::Difference(n)) => place = place.gone_to(ui, two, room, layout, n),
        Some(To::Down(y)) => place.offset.y = y,
        None => {}
    }
    let at = place.at(&layout.runs, room.view());
    let gutter = Gutter::for_both(ui, two.lines.texts);
    let pair = Pair {
        names: two.names,
        rows: (ROW, layout.pieces.len()),
        wide: room.wide,
    };
    let area = ScrollArea::new([room.across, room.down])
        .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible)
        .auto_shrink([false, false])
        .max_height(room.tall)
        // A sheet has the height it had last frame: this gives the lines
        // theirs at once.
        .min_scrolled_height(room.view())
        .scroll_offset(place.offset);
    let mut fold = None;
    let (now, lost) = focus::watch(ui, "the copies", |ui| {
        if strip.is_some() {
            ui.set_max_width(full.width() - room.strip);
        }
        super::file_panes::as_lines(ui);
        scroll_pair::show(ui, "file panes", pair, area, |ui, i, range| {
            // To the edge of its copy, however short the lines are.
            let (wide, lines) = (ui.max_rect().width(), ui.max_rect());
            for piece in &layout.pieces[range.clone()] {
                if let Some(f) = &piece.fold {
                    let differs = two.lines.rows[piece.pair].differs;
                    let line = (two.number(i, piece), differs);
                    if file_fold::draw(ui, f, line, &gutter, wide, i == 0) {
                        fold = Some(f.key);
                    }
                    continue;
                }
                let cell = two.cell(ui, i, piece, layout.is_long(piece.pair));
                draw_cell(ui, cell, two.whose[i], &gutter, wide);
            }
            if let Some(run) = at.map(|n| &layout.runs[n]) {
                // Round what shows of it, wherever that is scrolled to.
                let y = |row: usize| lines.top() + (row as f32 - range.start as f32) * ROW;
                let all = ui.clip_rect().x_range();
                let round = Rect::from_x_y_ranges(all, y(run.start)..=y(run.end));
                let line = Stroke::new(1.0, Palette::of(ui.ctx()).changed);
                ui.painter()
                    .rect_stroke(round, 0.0, line, StrokeKind::Inside);
            }
        })
    });
    if let Some(strip) = strip {
        strip.draw(ui, now.offset.y);
    }
    // The row over a stretch had it, and was scrolled out of sight.
    if lost && (room.down || room.across) {
        ui.memory_mut(|m| m.request_focus(now.stops[0]));
    }
    Went {
        place: Place {
            offset: now.offset,
            ..place
        },
        fold,
    }
}

impl<'a> Two<'a> {
    /// The number of the line that `piece` shows of copy `i`, from 1.
    fn number(&self, i: usize, piece: &Piece) -> usize {
        let row = self.lines.rows[piece.pair];
        [row.left, row.right][i].map_or(0, |line| line + 1)
    }

    /// What `piece` shows of copy `i`. `long` says that more rows than one
    /// have a part of its lines.
    fn cell(&self, ui: &Ui, i: usize, piece: &Piece, long: bool) -> Cell<'a> {
        let row = self.lines.rows[piece.pair];
        let both = row.left.is_some() && row.right.is_some();
        let text = self.lines.pair(piece.pair)[i];
        let mark = match Mark::of(piece.differs, both) {
            Mark::Only if self.in_order && i == 0 => Mark::Removed,
            mark => mark,
        };
        let line = piece.has[i].then(|| Line {
            number: self.number(i, piece),
            goes_on: piece.at[i].start > 0,
            mark,
            text: &text[piece.at[i].clone()],
            parts: marks(text, i, &piece.at, self.lines.within(piece.pair)),
        });
        Cell {
            fill: tint(&Palette::of(ui.ctx()), piece.differs, piece.has[i]),
            held: long && row.differs,
            line,
        }
    }
}

#[cfg(test)]
#[path = "file_pair_tests.rs"]
mod tests;
