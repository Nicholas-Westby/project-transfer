//! What a row of a copy shows of a line's text, and which of it differs
//! from what it faces, in characters as they are drawn.

use crate::viewer::text::{LONGEST, column_after, cut_at, expand_tabs};
use crate::viewer::within::Stretch;
use std::borrow::Cow;
use std::ops::Range;

/// What differs of the text of copy `i` on one row, in characters as they
/// are drawn. The row has `at` of the lines of both copies, which differ in
/// `all`. The "…" a long line ends in stands for the rest.
pub(super) fn marks(
    line: &str,
    i: usize,
    at: &[Range<usize>; 2],
    all: &[Stretch],
) -> Vec<Range<usize>> {
    let (text, here, there) = (&line[at[i].clone()], &at[i], &at[1 - i]);
    let first = all.partition_point(|s| s[0].end < at[0].start && s[1].end < at[1].start);
    let near = all[first..]
        .iter()
        .take_while(|s| s[0].start <= at[0].end && s[1].start <= at[1].end);
    let on_row = near.filter_map(|s| {
        let (part, other) = (&s[i], &s[1 - i]);
        // Where only the other has something, on the row that starts there.
        if part.is_empty() {
            return there.contains(&other.start).then(|| part.clone());
        }
        let part = part.start.max(here.start)..part.end.min(here.end);
        (!part.is_empty()).then(|| without_blanks(line, part))
    });
    let long = cut_at(text).is_some();
    let mut column = Column::of(text);
    let mut marks = Vec::new();
    for r in on_row {
        let start = column.of_byte(r.start - here.start);
        if long && start >= LONGEST {
            // The "…" is all there is of this one and those after it.
            marks.push(LONGEST..LONGEST + 1);
            break;
        }
        marks.push(start..column.of_byte(r.end - here.start));
    }
    marks
}

/// Goes through a text once, however many places of it are asked for: with
/// its lines on one row each, a row can have hundreds.
struct Column<'a> {
    rest: std::str::Chars<'a>,
    byte: usize,
    column: usize,
}

impl Column<'_> {
    fn of(text: &str) -> Column<'_> {
        Column {
            rest: text.chars(),
            byte: 0,
            column: 0,
        }
    }

    /// How many characters are drawn before `byte`, which is no earlier than
    /// the one asked for before it, with the "…".
    fn of_byte(&mut self, byte: usize) -> usize {
        while self.byte < byte
            && self.column <= LONGEST
            && let Some(c) = self.rest.next()
        {
            self.byte += c.len_utf8();
            self.column = column_after(self.column, c);
        }
        self.column.min(LONGEST + 1)
    }
}

/// `part` of `line` without the blanks at its ends, which say nothing
/// beside the words that changed.
fn without_blanks(line: &str, part: Range<usize>) -> Range<usize> {
    let text = &line[part.clone()];
    let start = part.start + text.len() - text.trim_start().len();
    match text.trim().len() {
        0 => part,
        some => start..start + some,
    }
}

/// What of `text` can matter to how it is drawn: a minified line can be a
/// megabyte.
fn head(text: &str) -> &str {
    let end = text.char_indices().nth(LONGEST + 1);
    end.map_or(text, |(i, _)| &text[..i])
}

/// `text` as drawn: tabs as spaces, cut to `LONGEST` characters.
pub(super) fn shown_line(text: &str) -> Cow<'_, str> {
    cut(expand_tabs(head(text)))
}

/// `line`, cut to `LONGEST` characters for drawing.
fn cut(line: Cow<'_, str>) -> Cow<'_, str> {
    match line.char_indices().nth(LONGEST) {
        Some((i, _)) => Cow::Owned(format!("{}…", &line[..i])),
        None => line,
    }
}

#[cfg(test)]
#[path = "file_marks_tests.rs"]
mod tests;
