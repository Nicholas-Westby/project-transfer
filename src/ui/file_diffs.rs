//! What differs between two copies, in words: how many differences there
//! are and where, buttons that bring the one before or after into view, and
//! which one that is. The tint shows the same thing to the eye alone.

use super::file_pair::{Room, Two};
use super::file_place::Place;
use super::theme::Palette;
use super::{focus, held, rows, said, widgets};
use crate::viewer::rows::Row;
use egui::{Align2, Sense, TextStyle, Ui, vec2};
use std::ops::Range;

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

/// The buttons that go from one difference to the next.
const BUTTONS: [&str; 2] = ["Previous difference", "Next difference"];

/// Which of `all` differences a person is at, counted from 1.
fn count(at: usize, all: usize) -> Option<String> {
    // The sentence says where the only one is.
    (all > 1).then(|| format!("{at} of {all}"))
}

/// Whether `sentence` fits on one line with the buttons and the count of
/// `all` differences.
pub fn fits(ui: &Ui, sentence: &str, all: usize) -> bool {
    let (gap, pad) = (ui.spacing().item_spacing.x, ui.spacing().button_padding.x);
    let button = |text| gap + widgets::text_width(ui, text) + 2.0 * pad;
    let buttons: f32 = BUTTONS.into_iter().map(button).sum();
    let count = count(all, all).map_or(0.0, |c| gap + widgets::text_width(ui, c));
    widgets::text_width(ui, sentence) + buttons + count <= ui.available_width()
}

/// The buttons, after `sentence` if it goes there, for `two` copies in `room`
/// that are at `place`, and which of the differences that is. Returns where
/// a button took them.
pub fn bar(
    ui: &mut Ui,
    two: &Two<'_>,
    room: &Room,
    sentence: Option<&str>,
    place: Place,
) -> Option<Place> {
    if two.runs.is_empty() {
        return None;
    }
    let beside = place.beside(two.runs, room.view());
    let mut to = None;
    ui.horizontal_wrapped(|ui| {
        if let Some(sentence) = sentence {
            widgets::muted(ui, sentence);
        }
        for (words, n) in BUTTONS.into_iter().zip(beside) {
            // By its name: the sentence is over the row in some windows, and
            // the keyboard would go from one button to the other.
            let add = |ui: &mut Ui| held::button(ui, n.is_some(), egui::Button::new(words));
            let pad = 2.0 * ui.spacing().button_padding.x;
            rows::room_for(ui, widgets::text_width(ui, words) + pad);
            if focus::keep(ui, words, add).clicked() {
                to = n;
            }
        }
        let all = two.runs.len();
        if let Some(widest) = count(all, all) {
            let now = place.at(two.runs, room.view());
            // The room of the longest, also between two differences, where
            // it says none: nothing beside or under it moves.
            let size = vec2(
                widgets::text_width(ui, widest),
                ui.text_style_height(&TextStyle::Body),
            );
            let (rect, r) = ui.allocate_exact_size(size, Sense::hover());
            if let Some(now) = now.and_then(|n| count(n + 1, all)) {
                let (at, ink) = (rect.left_center(), Palette::of(ui.ctx()).ink);
                let font = TextStyle::Body.resolve(ui.style());
                ui.painter().text(at, Align2::LEFT_CENTER, &now, font, ink);
                said::label(&r, &now);
                said::polite(ui, &r);
            }
        }
    });
    to.map(|n| place.gone_to(ui, two, room, n))
}

#[cfg(test)]
#[path = "file_diffs_tests.rs"]
mod tests;
