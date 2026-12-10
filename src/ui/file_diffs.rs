//! What differs between two copies, in words: how many differences there
//! are and where, and buttons that bring the one before or after into
//! view. The tint shows the same thing to the eye alone.

use super::file_panes::ROW;
use super::theme::Palette;
use crate::viewer::rows::Row;
use egui::{Label, RichText, Ui, Vec2};
use std::ops::Range;

/// Lines of the copies kept in view above a difference brought into view.
const ABOVE: f32 = 2.0;
/// The most differences the sentence names one by one.
const NAMED: usize = 5;

/// The runs of rows where the copies differ, in order.
pub fn runs(rows: &[Row]) -> Vec<Range<usize>> {
    let mut runs: Vec<Range<usize>> = Vec::new();
    for i in (0..rows.len()).filter(|&i| rows[i].differs) {
        match runs.last_mut() {
            Some(last) if last.end == i => last.end = i + 1,
            _ => runs.push(i..i + 1),
        }
    }
    runs
}

/// Where a run is, by the lines of the copy here, or of the copy on
/// `peer` for lines only that one has.
fn place(rows: &[Row], run: &Range<usize>, peer: &str) -> String {
    let lines = |side: fn(&Row) -> Option<usize>| -> Option<(usize, usize)> {
        let mut nums = rows[run.clone()].iter().filter_map(side);
        let first = nums.next()?;
        Some((first + 1, nums.next_back().unwrap_or(first) + 1))
    };
    let (span, there) = match lines(|r| r.left) {
        Some(span) => (span, ""),
        None => match lines(|r| r.right) {
            Some(span) => (span, " on "),
            None => return String::new(),
        },
    };
    let at = match span {
        (a, b) if a == b => format!("line {a}"),
        (a, b) => format!("lines {a} to {b}"),
    };
    if there.is_empty() {
        at
    } else {
        format!("{at}{there}{peer}")
    }
}

/// "2 differences: line 7 and lines 120 to 121."
pub fn sentence(rows: &[Row], runs: &[Range<usize>], peer: &str) -> String {
    let count = match runs.len() {
        1 => "1 difference".to_string(),
        n => format!("{n} differences"),
    };
    let mut named: Vec<String> = runs
        .iter()
        .take(NAMED)
        .map(|r| place(rows, r, peer))
        .collect();
    if runs.len() > NAMED {
        named.push(format!("{} more", runs.len() - NAMED));
    }
    let list = match named.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    };
    format!("{count}: {list}.")
}

/// The offset that shows the run starting at `row`, a little above it.
fn showing(row: usize) -> f32 {
    ((row as f32 - ABOVE) * ROW).max(0.0)
}

/// The sentence, and Previous difference and Next difference, for panes
/// scrolled to `offset`. Returns the offset a button moved them to.
pub fn bar(ui: &mut Ui, rows: &[Row], peer: &str, offset: Vec2) -> Option<Vec2> {
    let runs = runs(rows);
    if runs.is_empty() {
        return None;
    }
    let muted = Palette::of(ui.ctx()).muted();
    let tops: Vec<f32> = runs.iter().map(|r| showing(r.start)).collect();
    // Half a line either way: where a button left the panes counts as at it.
    let before = tops
        .iter()
        .rev()
        .find(|t| **t < offset.y - ROW / 2.0)
        .copied();
    let after = tops.iter().find(|t| **t > offset.y + ROW / 2.0).copied();
    let mut to = None;
    ui.horizontal_wrapped(|ui| {
        ui.add(Label::new(RichText::new(sentence(rows, &runs, peer)).color(muted)).wrap());
        let previous = egui::Button::new("Previous difference");
        if super::held::button(ui, before.is_some(), previous).clicked() {
            to = before;
        }
        let next = egui::Button::new("Next difference");
        if super::held::button(ui, after.is_some(), next).clicked() {
            to = after;
        }
    });
    to.map(|y| Vec2::new(offset.x, y))
}

#[cfg(test)]
#[path = "file_diffs_tests.rs"]
mod tests;
