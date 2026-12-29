//! Where a line that is longer than its copy is wide goes on in the next
//! row. Two lines that face each other break at the same place of what they
//! share. Broken each by itself, one word more early in a line would have
//! all that follows it out of step.

use super::file_marks::shown_line;
use crate::viewer::text::column_after;
use crate::viewer::within::{Stretch, first_sign};
use std::ops::Range;

/// The signs that a long run without blanks breaks after, as in data and in
/// addresses.
const BREAKS: &[char] = &[
    ',', ';', ')', ']', '}', '{', '>', '/', '\\', '&', '|', '?', '=',
];

/// What one row shows of two lines, in bytes of each.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub at: [Range<usize>; 2],
    /// Some of it differs.
    pub differs: bool,
}

/// What writes lines into rows.
pub struct Pen<'a> {
    /// How wide a row is.
    pub wide: f32,
    /// How wide a plain character is, which are all alike, and any other
    /// sign.
    pub plain: f32,
    pub sign: &'a mut dyn FnMut(&str) -> f32,
}

/// How far a row is written.
#[derive(Clone, Copy, Default)]
struct Spot {
    x: f32,
    column: usize,
}

fn far([a, b]: &[Spot; 2]) -> f32 {
    a.x.max(b.x)
}

impl Pen<'_> {
    /// Whether `line` is sure to fit in one row. No character is wider for
    /// each of its bytes than a plain one, but for a tab.
    pub fn fits(&self, line: &str) -> bool {
        line.len() as f32 * self.plain <= self.wide && !line.contains('\t')
    }

    /// How wide `line` is on a row of its own, as much of it as shows.
    pub fn length(&mut self, line: &str) -> f32 {
        let (line, mut to) = (shown_line(line), Spot::default());
        let mut rest = &line[..];
        while !rest.is_empty() {
            let sign = first_sign(rest);
            to = self.after(to, sign);
            rest = &rest[sign.len()..];
        }
        to.x
    }

    /// Where a row that is written to `from` is with `sign` after it.
    fn after(&mut self, from: Spot, sign: &str) -> Spot {
        if matches!(sign.as_bytes(), [b' '..=b'~']) {
            return Spot {
                x: from.x + self.plain,
                column: from.column + 1,
            };
        }
        let column = sign.chars().fold(from.column, column_after);
        let wide = match sign.starts_with('\t') {
            true => (column - from.column) as f32 * self.plain,
            false => (self.sign)(sign),
        };
        Spot {
            x: from.x + wide,
            column,
        }
    }

    /// Writes `text` on after each of `spots`, as far as all of them have
    /// room for it. Returns how many bytes of it that is: up to a blank or a
    /// sign in the second half of the row, if there is one, and no word is cut
    /// that can go on the next row whole.
    fn write(&mut self, text: &str, spots: &mut [Spot; 2]) -> usize {
        let (from, half) = (far(spots), self.wide / 2.0);
        let (mut blank, mut sign) = (None, None);
        let mut i = 0;
        while i < text.len() {
            let one = first_sign(&text[i..]);
            let next = spots.map(|s| self.after(s, one));
            let x = far(&next);
            // One has to go somewhere.
            if x > self.wide && (i > 0 || from > 0.0) {
                if one == " " {
                    // It goes over the end, where nobody misses it.
                    spots.iter_mut().for_each(|s| s.x = self.wide);
                    return i + 1;
                }
                let whole = if from >= half { 0 } else { i };
                return blank.or(sign).unwrap_or(whole);
            }
            *spots = next;
            i += one.len();
            if x >= half {
                if one.starts_with(char::is_whitespace) {
                    blank = Some(i);
                } else if one.starts_with(BREAKS) {
                    sign = Some(i);
                }
            }
        }
        text.len()
    }
}

/// The rows that two lines take, which differ in `stretches` and are the
/// same between them. There is one at least.
pub fn steps(lines: [&str; 2], stretches: &[Stretch], pen: &mut Pen<'_>) -> Vec<Step> {
    let mut page = Page {
        lines,
        rows: Vec::new(),
        from: [0, 0],
        to: [0, 0],
        spots: Default::default(),
        differs: false,
    };
    for s in stretches {
        page.same(pen, s[0].start);
        page.changed(pen, [s[0].end, s[1].end]);
    }
    page.same(pen, lines[0].len());
    page.end_row();
    page.rows
}

/// Two lines as they are written side by side.
struct Page<'a> {
    lines: [&'a str; 2],
    rows: Vec<Step>,
    /// Where in each line this row starts, and how far it is written.
    from: [usize; 2],
    to: [usize; 2],
    spots: [Spot; 2],
    /// Something on this row differs.
    differs: bool,
}

impl Page<'_> {
    fn end_row(&mut self) {
        let at = [0, 1].map(|i| self.from[i]..self.to[i]);
        let differs = std::mem::take(&mut self.differs);
        self.rows.push(Step { at, differs });
        self.from = self.to;
        self.spots = Default::default();
    }

    /// Writes what both lines have next, up to `end` of the left one.
    fn same(&mut self, pen: &mut Pen<'_>, end: usize) {
        while self.to[0] < end {
            let text = &self.lines[0][self.to[0]..end];
            let n = pen.write(text, &mut self.spots);
            self.to = self.to.map(|t| t + n);
            if n < text.len() {
                self.end_row();
            }
        }
    }

    /// Writes what each has next by itself, up to `ends`.
    fn changed(&mut self, pen: &mut Pen<'_>, ends: [usize; 2]) {
        // A line with nothing in it that only one side has.
        self.differs |= self.to == ends;
        // Where one has no more room on this row, both start on the next, or
        // a word would stand a row above the one it is instead of.
        let mut starts = |i: usize| {
            let text = &self.lines[i][self.to[i]..ends[i]];
            text.is_empty() || pen.write(text, &mut [self.spots[i]; 2]) > 0
        };
        if !(starts(0) && starts(1)) {
            self.end_row();
        }
        loop {
            for (i, end) in ends.into_iter().enumerate() {
                let text = &self.lines[i][self.to[i]..end];
                let mut its = [self.spots[i]; 2];
                let n = pen.write(text, &mut its);
                self.spots[i] = its[0];
                self.to[i] += n;
                self.differs |= n > 0;
            }
            if self.to == ends {
                return;
            }
            // The side that is done waits for the other one.
            self.end_row();
        }
    }
}

#[cfg(test)]
#[path = "file_wrap_tests.rs"]
mod tests;
