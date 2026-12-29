//! Where two copies of a file are scrolled to, which of their differences a
//! person is at there, and what brings another one into view: up and down,
//! and sideways where a row is longer than its copy is wide.

use super::file_layout::Layout;
use super::file_line::{ROW, reach};
use super::file_marks::marks;
use super::file_pair::Two;
use super::file_room::Room;
use crate::viewer::rows::Row;
use egui::{Ui, Vec2, vec2};
use std::ops::Range;

/// Rows of the copies kept in view above a difference brought into view,
/// where that leaves as much under it.
const ABOVE: f32 = 2.0;

/// Where two copies are, and the difference they were taken to last.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub offset: Vec2,
    pub to: Option<usize>,
}

/// What two copies have at the top of their view, by their text: a place by
/// rows is another one once their lines are laid out otherwise.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Top {
    pair: usize,
    at: [usize; 2],
    /// It is the row over a stretch that is the same.
    fold: bool,
    /// How much of the row is over the edge.
    over: f32,
}

impl Top {
    /// The same place of the copy here, once `rows` has the other one beside
    /// it. Before that, each line of it was a pair of its own.
    pub fn beside(self, rows: &[Row]) -> Top {
        let pair = rows.iter().position(|r| r.left == Some(self.pair));
        Top {
            pair: pair.unwrap_or_default(),
            at: [self.at[0], usize::MAX],
            ..self
        }
    }

    /// What is at the top of rows that are scrolled down to `y`.
    pub fn of(layout: &Layout, y: f32) -> Top {
        let row = (y / ROW).floor().max(0.0) as usize;
        let row = row.min(layout.pieces.len().saturating_sub(1));
        layout.pieces.get(row).map_or_else(Top::default, |p| Top {
            pair: p.pair,
            at: [p.at[0].start, p.at[1].start],
            fold: p.fold.is_some(),
            over: y - row as f32 * ROW,
        })
    }

    /// How far down the rows scroll to have it at the top.
    pub fn down(&self, layout: &Layout) -> f32 {
        if layout.pieces.is_empty() {
            return 0.0;
        }
        let row = layout.row_of(self.pair, self.at);
        let over = |r: usize| layout.pieces[r].fold.is_some_and(|f| f.open);
        let row = match row.checked_sub(1) {
            Some(before) if self.fold && over(before) => before,
            _ => row,
        };
        row as f32 * ROW + self.over
    }
}

impl Place {
    /// Where the copies start: at their first difference, which is why they
    /// were opened, but no further down than it takes to see all of it.
    pub fn opening(ui: &Ui, two: &Two<'_>, room: &Room, layout: &Layout) -> Place {
        let Some(first) = layout.runs.first() else {
            return Place::default();
        };
        let mut place = Place::default().gone_to(ui, two, room, layout, 0);
        if first.end as f32 * ROW <= room.view() {
            place.offset.y = 0.0;
        }
        place
    }

    /// Where the copies go from here to show their difference `n`.
    pub fn gone_to(self, ui: &Ui, two: &Two<'_>, room: &Room, layout: &Layout, n: usize) -> Place {
        let x = across(ui, two, room, layout, n, self.offset.x);
        let first = layout.runs[n].start;
        let mut y = showing(first, room.view());
        // With the start of a line that takes several rows, which has its
        // number, unless that is far up.
        let line = layout.top_of(layout.pieces[first].pair);
        if (first - line) as f32 <= above(room.view()) {
            y = y.min(line as f32 * ROW);
        }
        let y = y.min(room.end());
        Place {
            offset: vec2(x, y),
            to: Some(n),
        }
    }

    /// The same place in rows laid out anew, as `layout`: with `top` at the
    /// top, unless that takes out of sight the difference `at`, which a person
    /// was at.
    pub fn relaid(
        self,
        ui: &Ui,
        two: &Two<'_>,
        room: &Room,
        layout: &Layout,
        (top, at): (Top, Option<usize>),
    ) -> Place {
        let offset = vec2(self.offset.x, top.down(layout));
        let offset = offset.min(vec2(room.side(), room.end()));
        let place = Place { offset, ..self };
        let Some(n) = at.filter(|n| *n < layout.runs.len()) else {
            return place;
        };
        let there = place.gone_to(ui, two, room, layout, n);
        let first = layout.runs[n].start as f32 * ROW;
        match place.offset.y <= first && first + ROW <= place.offset.y + room.view() {
            true => Place {
                offset: vec2(there.offset.x, place.offset.y),
                ..place
            },
            false => there,
        }
    }

    /// Which of the differences `runs` a person is at, who sees `view`
    /// points of the rows: the one the copies were taken to last while any
    /// of it shows, or else the first that does.
    pub fn at(&self, runs: &[Range<usize>], view: f32) -> Option<usize> {
        // Half a row of it counts, either way.
        let bottom = self.offset.y + view - ROW / 2.0;
        let shows = |n: &usize| {
            let run = runs.get(*n);
            run.is_some_and(|r| !self.is_past(r) && (r.start as f32 * ROW) < bottom)
        };
        let first = || Some(self.passed(runs)).filter(shows);
        self.to.filter(shows).or_else(first)
    }

    /// The differences before and after the one a person is at. Where none
    /// shows, those before and after what does.
    pub fn beside(&self, runs: &[Range<usize>], view: f32) -> [Option<usize>; 2] {
        let (before, after) = match self.at(runs, view) {
            Some(n) => (n, n + 1),
            None => (self.passed(runs), self.passed(runs)),
        };
        let after = Some(after).filter(|n| *n < runs.len());
        [before.checked_sub(1), after]
    }

    fn is_past(&self, run: &Range<usize>) -> bool {
        run.end as f32 * ROW <= self.offset.y + ROW / 2.0
    }

    /// How many of `runs` are over what shows.
    fn passed(&self, runs: &[Range<usize>]) -> usize {
        runs.partition_point(|r| self.is_past(r))
    }
}

/// How far down copies that show `view` points scroll to show the difference
/// that starts at `row`, a little below their top.
pub fn showing(row: usize, view: f32) -> f32 {
    ((row as f32 - ABOVE.min(above(view))) * ROW).max(0.0)
}

/// How many rows can be above one that shows in `view` points with as many
/// under it.
fn above(view: f32) -> f32 {
    ((view / ROW - 1.0) / 2.0).floor().max(0.0)
}

/// How far sideways copies scroll from `x` to show the difference `n`: no
/// further where it shows as it is, and back to the start of the rows where
/// it shows there. Elsewhere the row would read the same in both.
fn across(ui: &Ui, two: &Two<'_>, room: &Room, layout: &Layout, n: usize, x: f32) -> f32 {
    let (from, to) = differs(ui, two, layout, n).unwrap_or_default();
    let wide = room.text();
    // Enough of it to see what it is, and as much of what is before it.
    let some = wide / 4.0;
    let shows = |x: f32| x <= from && to.min(from + some) <= x + wide;
    if shows(x) {
        x
    } else if shows(0.0) {
        0.0
    } else {
        (from - some).clamp(0.0, room.side())
    }
}

/// From where to where the first row of the difference `n` differs, in
/// points from the start of its text. None where all of it does.
fn differs(ui: &Ui, two: &Two<'_>, layout: &Layout, n: usize) -> Option<(f32, f32)> {
    let piece = &layout.pieces[layout.runs[n].start];
    let all = two.lines.within(piece.pair);
    let all = match two.lines.differences[n].within.clone() {
        Some(some) => &all[some],
        None => all,
    };
    let lines = two.lines.pair(piece.pair);
    let sides = [0, 1].into_iter().filter_map(|i| {
        let marks = marks(lines[i], i, &piece.at, all);
        let text = &lines[i][piece.at[i].clone()];
        let at = |n: usize| reach(ui, text, n);
        Some((at(marks.first()?.start), at(marks.last()?.end)))
    });
    sides.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

#[cfg(test)]
#[path = "file_place_tests.rs"]
mod tests;
