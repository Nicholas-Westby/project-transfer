//! What differs between two copies, in words: how many differences there
//! are and where, buttons that bring the one before or after into view, and
//! which one that is. The tint shows the same thing to the eye alone.

use super::file_layout::{Layout, Lines};
use super::file_place::Place;
use super::file_room::Room;
use super::theme::Palette;
use super::{focus, held, rows, said, widgets};
use crate::units;
use crate::viewer::Shown;
use crate::viewer::differences::Difference;
use crate::viewer::rows::Row;
use crate::viewer::text::LONGEST;
use egui::{Align2, Sense, TextStyle, Ui, vec2};

/// The most places the sentence names one by one.
const NAMED: usize = 5;
/// The most of a change that is said, in characters of each copy.
const SAID: usize = 80;

/// Where a difference is, by the lines of the copy on the left, or of the
/// other one for lines only that one has, which is `right`: "on Desk".
fn place(rows: &[Row], d: &Difference, right: &str) -> String {
    let lines = |side: fn(&Row) -> Option<usize>| -> Option<(usize, usize)> {
        let mut nums = rows[d.rows.clone()].iter().filter_map(side);
        let first = nums.next()?;
        Some((first + 1, nums.next_back().unwrap_or(first) + 1))
    };
    let (span, there) = match lines(|r| r.left) {
        Some(span) => (span, false),
        None => match lines(|r| r.right) {
            Some(span) => (span, true),
            None => return String::new(),
        },
    };
    let at = match span {
        (a, b) if a == b => format!("line {a}"),
        (a, b) => format!("lines {a} to {b}"),
    };
    match there {
        true => format!("{at} {right}"),
        false => at,
    }
}

/// What `shown` differs in, where the copy on the right is `right` and long
/// lines go on in the next row if they `wrap`.
pub fn summary(shown: &Shown, right: &str, wrap: bool) -> String {
    let all = sentence(&shown.rows, &shown.differences, right, shown.cut());
    if wrap || !shown.past_cut {
        return all;
    }
    let most = units::count(LONGEST);
    format!(
        "{all} Lines are cut here after {most} characters. Tick Wrap lines to see what differs \
         further on."
    )
}

/// "3 differences: line 7 (2 places) and lines 120 to 121 on Desk.", where
/// the copy on the right is `right`. With `part`, the copies were read only
/// so far, and the rest may differ as well.
fn sentence(rows: &[Row], all: &[Difference], right: &str, part: bool) -> String {
    let count = match all.len() {
        1 => "1 difference".to_string(),
        n => format!("{n} differences"),
    };
    let of = if part { " in the part shown" } else { "" };
    let mut named = Vec::new();
    let mut rest = all;
    while let [first, ..] = rest
        && named.len() < NAMED
    {
        // Those of one long line are said at once.
        let one = |d: &&Difference| d.within.is_some() && d.rows == first.rows;
        let places = rest.iter().take_while(one).count().max(1);
        named.push(match places {
            1 => place(rows, first, right),
            n => format!("{} ({n} places)", place(rows, first, right)),
        });
        rest = &rest[places..];
    }
    if !rest.is_empty() {
        named.push(format!("{} more", rest.len()));
    }
    let list = match named.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    };
    format!("{count}{of}: {list}.")
}

/// A difference as whoever doesn't see it is told it: "Line 7: “second” here,
/// “fourth” on Desk." `whose` says whose each copy is.
fn told(lines: &Lines<'_>, d: &Difference, whose: [&str; 2]) -> String {
    let at = place(lines.rows, d, whose[1]);
    let at = format!("{}{}", at[..1].to_uppercase(), &at[1..]);
    let within = lines.within(d.rows.start);
    let within = d.within.clone().map_or(within, |some| &within[some]);
    let (Some(first), Some(last), 1) = (within.first(), within.last(), d.rows.len()) else {
        return format!("{at}.");
    };
    let line = lines.pair(d.rows.start);
    let [here, there] = [0, 1].map(|i| {
        let text = line[i][first[i].start..last[i].end].trim();
        match text.char_indices().nth(SAID) {
            _ if text.is_empty() => format!("nothing {}", whose[i]),
            Some((end, _)) => format!("“{}…” {}", &text[..end], whose[i]),
            None => format!("“{text}” {}", whose[i]),
        }
    });
    format!("{at}: {here}, {there}.")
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

/// Two copies as they stand, for the buttons that move them.
pub struct Stand<'a> {
    pub lines: &'a Lines<'a>,
    pub whose: [&'a str; 2],
    pub room: &'a Room,
    pub layout: &'a Layout,
    pub place: Place,
}

/// The buttons for two copies, after `sentence` if it goes there, and which
/// of the differences they are at. Returns the one a button goes to.
pub fn bar(ui: &mut Ui, two: &Stand<'_>, sentence: Option<&str>) -> Option<usize> {
    let (runs, view) = (&two.layout.runs, two.room.view());
    let all = runs.len();
    if all == 0 {
        return None;
    }
    let mut to = None;
    ui.horizontal_wrapped(|ui| {
        if let Some(sentence) = sentence {
            widgets::muted(ui, sentence);
        }
        for (words, n) in BUTTONS.into_iter().zip(two.place.beside(runs, view)) {
            // By its name: the sentence is over the row in some windows, and
            // the keyboard would go from one button to the other.
            let add = |ui: &mut Ui| held::button(ui, n.is_some(), egui::Button::new(words));
            let pad = 2.0 * ui.spacing().button_padding.x;
            rows::room_for(ui, widgets::text_width(ui, words) + pad);
            if focus::keep(ui, words, add).clicked() {
                to = n;
            }
        }
        if let Some(widest) = count(all, all) {
            // The room of the longest, also between two differences, where
            // it says none: nothing beside or under it moves.
            let size = vec2(
                widgets::text_width(ui, widest),
                ui.text_style_height(&TextStyle::Body),
            );
            let (rect, r) = ui.allocate_exact_size(size, Sense::hover());
            let now = two.place.at(runs, view);
            if let Some((n, now)) = now.and_then(|n| Some((n, count(n + 1, all)?))) {
                let (at, ink) = (rect.left_center(), Palette::of(ui.ctx()).ink);
                let font = TextStyle::Body.resolve(ui.style());
                ui.painter().text(at, Align2::LEFT_CENTER, &now, font, ink);
                let told = told(two.lines, &two.lines.differences[n], two.whose);
                said::label(&r, &format!("{now}. {told}"));
                said::polite(ui, &r);
            }
        }
    });
    to
}

#[cfg(test)]
#[path = "file_diffs_tests.rs"]
mod tests;
