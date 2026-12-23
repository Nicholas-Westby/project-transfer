//! Two copies of a file side by side in the viewer, lined up line by line
//! and scrolled as one.

use super::file_line::{Gutter, Line, Mark, ROW, content_width, draw_line, parts, tint};
use super::file_place::Place;
use super::file_strip::{self, Strip, To};
use super::scroll_pair::{self, Pair, half};
use super::theme::Palette;
use crate::viewer::rows::Row;
use crate::viewer::text::Text;
use egui::{Rect, ScrollArea, Stroke, StrokeKind, Ui, scroll_area::ScrollBarVisibility};
use std::ops::Range;

/// Two copies of a file, lined up by `rows`.
#[derive(Clone, Copy)]
pub struct Two<'a> {
    pub texts: [&'a Text; 2],
    pub rows: &'a [Row],
    /// The runs of rows where they differ.
    pub runs: &'a [Range<usize>],
    pub names: [&'a str; 2],
    /// Whose each is in a line's words: "here", "on Desktop Swift Heron".
    pub whose: [&'a str; 2],
}

impl<'a> Two<'a> {
    /// The two lines that face each other on `row`, if both copies have one.
    pub fn lines(&self, row: usize) -> Option<[&'a str; 2]> {
        let Row { left, right, .. } = self.rows[row];
        Some([self.texts[0].line(left?), self.texts[1].line(right?)])
    }

    /// What differs in each of the two lines of `row`.
    fn parts(&self, row: usize) -> Option<[Range<usize>; 2]> {
        let lines = self.lines(row).filter(|_| self.rows[row].differs);
        lines.and_then(parts)
    }
}

/// How two copies and their scroll bars share the room there is for them.
/// It is worked out before they are drawn, so that what goes over them
/// lines up with them, and nothing moves once a bar turns out to be needed.
#[derive(Clone, Copy, PartialEq)]
pub struct Room {
    /// How tall all of it is.
    tall: f32,
    /// How wide the longest line of the two is, its number included, how
    /// wide a number is and how wide a copy shows.
    wide: f32,
    number: f32,
    copy: f32,
    /// How tall all the lines are.
    lines: f32,
    /// How much a bar takes, with the gap before it, and the strip that
    /// shows where the copies differ.
    bar: f32,
    strip: f32,
    /// Whether the lines scroll sideways, and up and down.
    across: bool,
    down: bool,
}

impl Room {
    /// The room for `two` in what is left of `ui`'s width and `tall`
    /// points of height.
    pub fn new(ui: &Ui, two: &Two<'_>, tall: f32) -> Room {
        let widest = two.texts[0].widest.max(two.texts[1].widest);
        let number = Gutter::for_both(ui, two.texts).width;
        let mut room = Room {
            tall,
            wide: content_width(ui, widest) + number,
            number,
            copy: 0.0,
            lines: two.rows.len() as f32 * ROW,
            bar: ui.spacing().scroll.allocated_width(),
            strip: match two.runs.is_empty() {
                true => 0.0,
                false => file_strip::BESIDE,
            },
            across: false,
            down: false,
        };
        // Either bar takes room that can make the other one needed.
        for _ in 0..2 {
            room.down = room.lines > room.view();
            room.across = room.wide > half(ui.available_width() - room.beside());
        }
        room.down = room.lines > room.view();
        room.copy = half(ui.available_width() - room.beside());
        room
    }

    /// What is taken at the right of the two copies.
    pub fn beside(&self) -> f32 {
        match self.down {
            true => self.bar + self.strip,
            false => 0.0,
        }
    }

    /// How tall the part of the lines is that shows.
    pub fn view(&self) -> f32 {
        self.tall - if self.across { self.bar } else { 0.0 }
    }

    /// How far down the lines scroll.
    pub fn end(&self) -> f32 {
        (self.lines - self.view()).max(0.0)
    }

    /// How much of a line shows beside its number.
    pub fn text(&self) -> f32 {
        (self.copy - self.number).max(0.0)
    }

    /// How far sideways the lines scroll.
    pub fn side(&self) -> f32 {
        (self.wide - self.copy).max(0.0)
    }
}

/// Draws two copies side by side in `room`, scrolled to `place`, with the
/// strip that shows where they differ if they scroll. Returns the place
/// for the next frame: where the user moved them.
pub fn side_by_side(ui: &mut Ui, two: &Two<'_>, mut place: Place, room: &Room) -> Place {
    let Two {
        texts,
        rows,
        runs,
        names,
        whose,
    } = *two;
    let full = ui.available_rect_before_wrap();
    let strip = (room.down && room.strip > 0.0).then(|| Strip {
        rows,
        runs,
        at: file_strip::within(full, room.view()),
    });
    // Asked first, so that the lines follow the pointer in this frame.
    match strip.and_then(|s| s.moved(ui, place.offset.y)) {
        Some(To::Difference(n)) => place = place.gone_to(ui, two, room, n),
        Some(To::Down(y)) => place.offset.y = y,
        None => {}
    }
    let at = place.at(runs, room.view()).map(|n| &runs[n]);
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
        .scroll_offset(place.offset);
    let now = ui.scope(|ui| {
        if strip.is_some() {
            ui.set_max_width(full.width() - room.strip);
        }
        super::file_panes::as_lines(ui);
        scroll_pair::show(ui, "file panes", pair, area, |ui, i, range| {
            // To the edge of its copy, however short the lines are.
            let wide = ui.max_rect().width();
            let (lines, first) = (ui.max_rect(), range.start);
            for n in range {
                let row = &rows[n];
                let (this, other) = match i {
                    0 => (row.left, row.right),
                    _ => (row.right, row.left),
                };
                let fill = tint(&pal, row.differs, this.is_some());
                let line = this.map(|this| Line {
                    number: this + 1,
                    mark: Mark::of(*row, other.is_some()),
                    text: texts[i].line(this),
                    part: two.parts(n).map(|parts| parts[i].clone()),
                });
                draw_line(ui, line, whose[i], &gutter, wide, fill);
            }
            if let Some(run) = at {
                // Round what shows of it, wherever that is scrolled to.
                let y = |row: usize| lines.top() + (row as f32 - first as f32) * ROW;
                let all = ui.clip_rect().x_range();
                let round = Rect::from_x_y_ranges(all, y(run.start)..=y(run.end));
                let line = Stroke::new(1.0, pal.changed);
                ui.painter()
                    .rect_stroke(round, 0.0, line, StrokeKind::Inside);
            }
        })
    });
    if let Some(strip) = strip {
        strip.draw(ui, now.inner.y);
    }
    Place {
        offset: now.inner,
        ..place
    }
}

#[cfg(test)]
#[path = "file_pair_tests.rs"]
mod tests;
