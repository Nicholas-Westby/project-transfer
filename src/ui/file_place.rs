//! Where two copies of a file are scrolled to, which of their differences a
//! person is at there, and what brings another one into view: up and down,
//! and sideways where a line is longer than its copy is wide.

use super::file_line::{ROW, parts, reach};
use super::file_pair::{Room, Two};
use egui::{Ui, Vec2, vec2};
use std::ops::Range;

/// Lines of the copies kept in view above a difference brought into view,
/// where that leaves as much under it.
const ABOVE: f32 = 2.0;

/// Where two copies are, and the difference they were taken to last.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub offset: Vec2,
    pub to: Option<usize>,
}

impl Place {
    /// Where the copies start: at their first difference, which is why they
    /// were opened, but no further down than it takes to see all of it.
    pub fn opening(ui: &Ui, two: &Two<'_>, room: &Room) -> Place {
        let Some(first) = two.runs.first() else {
            return Place::default();
        };
        let mut place = Place::default().gone_to(ui, two, room, 0);
        if first.end as f32 * ROW <= room.view() {
            place.offset.y = 0.0;
        }
        place
    }

    /// Where the copies go from here to show their difference `n`.
    pub fn gone_to(self, ui: &Ui, two: &Two<'_>, room: &Room, n: usize) -> Place {
        let row = two.runs[n].start;
        let x = across(ui, two, room, row, self.offset.x);
        Place {
            offset: vec2(x, showing(row, room.view()).min(room.end())),
            to: Some(n),
        }
    }

    /// Which of the differences `runs` a person is at, who sees `view`
    /// points of the lines: the one the copies were taken to last while any
    /// of it shows, or else the first that does.
    pub fn at(&self, runs: &[Range<usize>], view: f32) -> Option<usize> {
        // Half a line of it counts, either way.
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
    let room = ((view / ROW - 1.0) / 2.0).floor().max(0.0);
    ((row as f32 - ABOVE.min(room)) * ROW).max(0.0)
}

/// How far sideways copies scroll from `x` to show what differs first on
/// `row`: no further where it shows as it is, and back to the start of the
/// lines where it shows there. Elsewhere the line would read the same in
/// both.
fn across(ui: &Ui, two: &Two<'_>, room: &Room, row: usize, x: f32) -> f32 {
    let (from, to) = differs(ui, two, row).unwrap_or_default();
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

/// From where to where the two lines of `row` differ, in points from their
/// start. None where they do from there on, or only one copy has the line.
fn differs(ui: &Ui, two: &Two<'_>, row: usize) -> Option<(f32, f32)> {
    let lines = two.lines(row)?;
    let parts = parts(lines)?;
    let ends = [0, 1].map(|i| reach(ui, lines[i], parts[i].end));
    // What comes before it is the same in both.
    Some((reach(ui, lines[0], parts[0].start), ends[0].max(ends[1])))
}

#[cfg(test)]
#[path = "file_place_tests.rs"]
mod tests;
