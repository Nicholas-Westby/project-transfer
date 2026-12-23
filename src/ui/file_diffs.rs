//! What differs between two copies, in words: how many differences there
//! are and where, and buttons that bring the one before or after into
//! view. The tint shows the same thing to the eye alone.

use super::file_panes::ROW;
use super::widgets;
use crate::viewer::rows::Row;
use egui::{Ui, Vec2};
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

/// "2 differences: line 7 and lines 120 to 121." With `part`, the copies
/// were read only so far, and the rest may differ as well.
pub fn sentence(rows: &[Row], runs: &[Range<usize>], peer: &str, part: bool) -> String {
    let count = match runs.len() {
        1 => "1 difference".to_string(),
        n => format!("{n} differences"),
    };
    let of = if part { " in the part shown" } else { "" };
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
    format!("{count}{of}: {list}.")
}

/// The offset that shows the run starting at `row`, a little above it.
pub fn showing(row: usize) -> f32 {
    ((row as f32 - ABOVE) * ROW).max(0.0)
}

/// Where copies that differ in `runs` start, of which `view` points show
/// and which scroll down to `end`: at their first difference, which is why
/// they were opened, or at the top if all of it shows there.
pub fn opening(runs: &[Range<usize>], view: f32, end: f32) -> f32 {
    match runs.first() {
        Some(run) if run.end as f32 * ROW > view => showing(run.start).min(end),
        _ => 0.0,
    }
}

/// The buttons that go from one difference to the next.
const BUTTONS: [&str; 2] = ["Previous difference", "Next difference"];

/// Whether `sentence` fits on one line with the buttons.
pub fn fits(ui: &Ui, sentence: &str) -> bool {
    let (gap, pad) = (ui.spacing().item_spacing.x, ui.spacing().button_padding.x);
    let button = |text| gap + widgets::text_width(ui, text) + 2.0 * pad;
    let buttons: f32 = BUTTONS.into_iter().map(button).sum();
    widgets::text_width(ui, sentence) + buttons <= ui.available_width()
}

/// The buttons, after `sentence` if it goes there, for copies that differ
/// in `runs`, scrolled to `offset`, which goes no further than `end`.
/// Returns the offset a button moved them to.
pub fn bar(
    ui: &mut Ui,
    runs: &[Range<usize>],
    sentence: Option<&str>,
    offset: Vec2,
    end: f32,
) -> Option<Vec2> {
    if runs.is_empty() {
        return None;
    }
    // Those on the last page are all in view at its end.
    let tops: Vec<f32> = runs.iter().map(|r| showing(r.start).min(end)).collect();
    // Half a line either way: where a button left the panes counts as at it.
    let before = tops
        .iter()
        .rev()
        .find(|t| **t < offset.y - ROW / 2.0)
        .copied();
    let after = tops.iter().find(|t| **t > offset.y + ROW / 2.0).copied();
    let mut to = None;
    ui.horizontal_wrapped(|ui| {
        if let Some(sentence) = sentence {
            widgets::muted(ui, sentence);
        }
        let previous = egui::Button::new(BUTTONS[0]);
        if super::held::button(ui, before.is_some(), previous).clicked() {
            to = before;
        }
        let next = egui::Button::new(BUTTONS[1]);
        if super::held::button(ui, after.is_some(), next).clicked() {
            to = after;
        }
    });
    to.map(|y| Vec2::new(offset.x, y))
}

#[cfg(test)]
#[path = "file_diffs_tests.rs"]
mod tests;
