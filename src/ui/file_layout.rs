//! How the lines of a file's copies are laid out in rows of one height:
//! each on a row, or long ones on as many as they need (`file_wrap`). A
//! long stretch of a line that is the same in both copies is folded: one
//! row stands for it, which its user can open.

use super::file_wrap::{Pen, Step, steps};
use crate::viewer::differences::Difference;
use crate::viewer::rows::Row;
use crate::viewer::text::Text;
use crate::viewer::within::Stretch;
use std::collections::BTreeSet;
use std::ops::Range;

/// Rows of a line kept before a change and after it, and at the line's
/// start.
const NEAR: usize = 2;
const START: usize = 1;
/// Fewer rows than this are never folded: one more row says so.
const LEAST: usize = 6;
/// The same for a line that is all the same, which is there to be read.
const LEAST_SAME: usize = 40;

/// Two copies' lines, as they were compared.
#[derive(Clone, Copy)]
pub struct Lines<'a> {
    pub texts: [&'a Text; 2],
    pub rows: &'a [Row],
    pub within: &'a [Box<[Stretch]>],
    pub differences: &'a [Difference],
}

impl<'a> Lines<'a> {
    /// The two lines of a pair, "" where a copy has none.
    pub fn pair(&self, n: usize) -> [&'a str; 2] {
        let Row { left, right, .. } = self.rows[n];
        let of = |i: usize, line: Option<usize>| line.map_or("", |l| self.texts[i].line(l));
        [of(0, left), of(1, right)]
    }

    pub fn within(&self, n: usize) -> &'a [Stretch] {
        self.within.get(n).map_or(&[], |w| w)
    }
}

/// What one row shows: a part of two lines that face each other, or all of
/// them.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// Which two lines, by their place in `Lines::rows`.
    pub pair: usize,
    /// What of each, in bytes.
    pub at: [Range<usize>; 2],
    /// Whether each copy has something here. An empty line is something.
    pub has: [bool; 2],
    pub differs: bool,
    /// The row says how much of the lines is the same here.
    pub fold: Option<Fold>,
}

/// The row over a stretch that is the same in both copies. Shut, it stands
/// for all of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fold {
    pub key: Key,
    pub characters: usize,
    pub open: bool,
}

/// Tells a stretch from the others, however wide the copies are: the pair
/// of lines, and how many changes of these are before it.
pub type Key = (usize, usize);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub pieces: Vec<Piece>,
    /// The first piece of each pair, and how many there are.
    tops: Vec<usize>,
    /// The rows of each difference, in order.
    pub runs: Vec<Range<usize>>,
    /// How wide the longest row is, where each line has one.
    pub wide: f32,
}

impl Layout {
    /// `lines`, each on one row, as wide as `pen` writes them.
    pub fn whole(lines: &Lines<'_>, pen: &mut Pen<'_>) -> Layout {
        let mut layout = Layout::default();
        for pair in 0..lines.rows.len() {
            layout.add_whole(lines, pair);
            for line in lines.pair(pair) {
                layout.wide = layout.wide.max(pen.length(line));
            }
        }
        layout.finish(lines)
    }

    /// `lines`, as `pen` writes them. What can be folded is, but for what is
    /// `open`.
    pub fn wrapped(lines: &Lines<'_>, pen: &mut Pen<'_>, open: &BTreeSet<Key>) -> Layout {
        let mut layout = Layout::default();
        for (pair, row) in lines.rows.iter().enumerate() {
            let [a, b] = lines.pair(pair);
            if pen.fits(a) && pen.fits(b) {
                layout.add_whole(lines, pair);
                continue;
            }
            let within = lines.within(pair);
            // They have nothing in common, or one copy has no such line.
            let alone = row.left.is_none() || row.right.is_none();
            let strangers = within.is_empty() && (alone || a != b);
            let all = [[0..a.len(), 0..b.len()]];
            let stretches = if strangers { &all } else { within };
            let mut steps = steps([a, b], stretches, pen);
            // Where a copy that was cut ends, nobody knows whether it does.
            steps.iter_mut().for_each(|s| s.differs &= row.differs);
            layout.tops.push(layout.pieces.len());
            match strangers {
                true => layout.add(row, pair, &steps, 0),
                false => layout.fold(lines, pair, &steps, open),
            }
        }
        layout.finish(lines)
    }

    fn add_whole(&mut self, lines: &Lines<'_>, pair: usize) {
        self.tops.push(self.pieces.len());
        let Row {
            left,
            right,
            differs,
        } = lines.rows[pair];
        self.pieces.push(Piece {
            pair,
            at: lines.pair(pair).map(|line| 0..line.len()),
            has: [left.is_some(), right.is_some()],
            differs,
            fold: None,
        });
    }

    /// Adds the rows `steps` of one pair, less what is folded.
    fn fold(&mut self, lines: &Lines<'_>, pair: usize, steps: &[Step], open: &BTreeSet<Key>) {
        let (row, last) = (&lines.rows[pair], steps.len());
        let any = steps.iter().any(|s| s.differs);
        let least = if any { LEAST } else { LEAST_SAME };
        let mut n = 0;
        while n < last {
            let from = |n: usize, differs| {
                let mut rows = n..last;
                rows.find(|&i| steps[i].differs == differs).unwrap_or(last)
            };
            // Rows that are the same, and then some that differ.
            let end = from(n, true);
            let next = from(end, false);
            let before = if n == 0 { START } else { NEAR };
            let after = if end < last { NEAR } else { 0 };
            let same = n + before..end.saturating_sub(after);
            if same.len() < least {
                self.add(row, pair, &steps[n..next], n);
            } else {
                self.add(row, pair, &steps[n..same.start], n);
                let open = self.add_fold(lines, pair, &steps[same.clone()], open);
                let rest = if open { same.start } else { same.end };
                self.add(row, pair, &steps[rest..next], rest);
            }
            n = next;
        }
    }

    /// Adds the row over `steps`, which are the same in both lines. Returns
    /// whether they are open.
    fn add_fold(
        &mut self,
        lines: &Lines<'_>,
        pair: usize,
        steps: &[Step],
        open: &BTreeSet<Key>,
    ) -> bool {
        let (first, last) = (&steps[0].at, &steps[steps.len() - 1].at);
        let all = [0, 1].map(|i| first[i].start..last[i].end);
        let changes = lines.within(pair);
        let before = changes.partition_point(|s| s[0].end <= all[0].start);
        let key = (pair, before);
        let open = open.contains(&key);
        let characters = lines.pair(pair)[0][all[0].clone()].chars().count();
        self.pieces.push(Piece {
            pair,
            at: match open {
                true => all.map(|r| r.start..r.start),
                false => all,
            },
            has: [true, true],
            differs: false,
            fold: Some(Fold {
                key,
                characters,
                open,
            }),
        });
        open
    }

    /// Adds `steps` of one pair, of which the first is number `n`.
    fn add(&mut self, row: &Row, pair: usize, steps: &[Step], n: usize) {
        let lines = [row.left, row.right];
        self.pieces.extend(steps.iter().enumerate().map(|(i, s)| {
            // An empty line is something.
            let has = |side: usize| lines[side].is_some() && (n + i == 0 || !s.at[side].is_empty());
            Piece {
                pair,
                at: s.at.clone(),
                has: [has(0), has(1)],
                differs: s.differs,
                fold: None,
            }
        }));
    }

    /// Notes where each difference is.
    fn finish(mut self, lines: &Lines<'_>) -> Layout {
        self.tops.push(self.pieces.len());
        let run = |d: &Difference| match &d.within {
            Some(some) => {
                let all = lines.within(d.rows.start);
                let first = self.start_of(d.rows.start, &all[some.start]);
                first..self.end_of(d.rows.start, &all[some.end - 1]).max(first) + 1
            }
            None => {
                let rows = self.tops[d.rows.start]..self.tops[d.rows.end];
                let differs = |i: &usize| self.pieces[*i].differs;
                let first = rows.clone().find(differs).unwrap_or(rows.start);
                first..rows.rev().find(differs).map_or(first + 1, |last| last + 1)
            }
        };
        self.runs = lines.differences.iter().map(run).collect();
        self
    }

    /// Whether the lines of `pair` take more than one row.
    pub fn is_long(&self, pair: usize) -> bool {
        self.tops[pair + 1] - self.tops[pair] > 1
    }

    /// The first row of `pair`.
    pub fn top_of(&self, pair: usize) -> usize {
        self.tops[pair]
    }

    /// The last row of `pair` that starts at `at` in its line on side `i`,
    /// or before.
    fn holding(&self, pair: usize, i: usize, at: usize) -> usize {
        let rows = self.tops[pair]..self.tops[pair + 1];
        let before = self.pieces[rows.clone()].partition_point(|p| p.at[i].start <= at);
        rows.start + before.saturating_sub(1)
    }

    fn start_of(&self, pair: usize, s: &Stretch) -> usize {
        let of = |i: usize| self.holding(pair, i, s[i].start);
        of(0).min(of(1))
    }

    fn end_of(&self, pair: usize, s: &Stretch) -> usize {
        let of = |i: usize| match s[i].is_empty() {
            true => 0,
            false => self.holding(pair, i, s[i].end - 1),
        };
        of(0).max(of(1))
    }

    /// The row that has what is at `at` in the lines of `pair`.
    pub fn row_of(&self, pair: usize, at: [usize; 2]) -> usize {
        self.holding(pair, 0, at[0])
            .min(self.holding(pair, 1, at[1]))
    }
}

#[cfg(test)]
#[path = "file_layout_tests.rs"]
pub(super) mod tests;
