//! How the sheet shows text another computer wrote: in full, but so that
//! nothing in it hides. A run of empty lines, of spaces or of one
//! character shows as how many there are, marks stacked on a character
//! past two as how many, and a character that shows nothing as its code,
//! each as a marker the window draws unlike text, so a long gap or wall
//! can't push a line out of sight and nothing invisible can change what a
//! line says. In a command, so does a character that could pass for ASCII,
//! as a shell doesn't read it as what it looks like. A marker's own
//! brackets, written as text, show as their codes too, so no text passes
//! for a marker. Each line keeps its number.

use super::Mark;
use super::chars::{MAX_MARKS, hides, is_mark, mimics};

/// The fewest empty lines in a row shown as how many there are.
pub const EMPTY_LINES: usize = 3;
/// The fewest spaces or tabs in a row shown as how many there are.
pub const SPACES: usize = 20;
/// The fewest of any other character in a row shown as how many there
/// are: more than a rule drawn with dashes takes, and fewer than make a
/// wall that pushes the rest of a line out of sight.
pub const SAME: usize = 40;
/// What a marker opens and closes with.
const BRACKETS: [char; 2] = ['‹', '›'];

/// Who reads a text besides the person deciding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reader {
    /// No one: words, such as a description.
    Person,
    /// A shell: a command's text.
    Shell,
}

/// A piece of a line as the sheet shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bit {
    /// Text as it is written.
    Text(String),
    /// What stands for what doesn't show: "‹14,998 empty lines›",
    /// "‹U+200B›".
    Marker(String),
}

/// A line as the sheet shows it, with how a change marks it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub mark: Mark,
    /// Its number, counted from 1, or for a run of empty lines that shows
    /// as one, the first one's.
    pub at: usize,
    pub bits: Vec<Bit>,
}

impl Line {
    /// The line as words: its text and markers one after the other.
    pub fn text(&self) -> String {
        let each = self.bits.iter().map(|b| match b {
            Bit::Text(t) | Bit::Marker(t) => t.as_str(),
        });
        each.collect()
    }

    /// Whether it holds a marker.
    pub fn marked(&self) -> bool {
        self.bits.iter().any(|b| matches!(b, Bit::Marker(_)))
    }
}

/// `text`, read by `reader`, as the sheet shows it, line by line.
pub fn fold(text: &str, reader: Reader) -> Vec<Line> {
    fold_marked(text.split('\n').map(|l| (Mark::Same, l)), reader)
}

/// The lines of a change as the sheet shows them: a run of empty lines
/// that fare alike shows as how many there are.
pub fn fold_marked<'a>(
    lines: impl IntoIterator<Item = (Mark, &'a str)>,
    reader: Reader,
) -> Vec<Line> {
    let mut out = Vec::new();
    let mut run: Vec<(usize, Mark, &str)> = Vec::new();
    for (n, (mark, line)) in lines.into_iter().enumerate() {
        let blank = line.chars().all(|c| c == ' ' || c == '\t');
        let joins = run.first().is_none_or(|(_, m, _)| *m == mark);
        if !(blank && joins) {
            flush(&mut out, &mut run, reader);
        }
        match blank {
            true => run.push((n + 1, mark, line)),
            false => out.push(Line {
                mark,
                at: n + 1,
                bits: bits(line, reader),
            }),
        }
    }
    flush(&mut out, &mut run, reader);
    out
}

/// Puts the blank lines `run` holds in `out`: as they are, or once there
/// are enough of them, as how many.
fn flush(out: &mut Vec<Line>, run: &mut Vec<(usize, Mark, &str)>, reader: Reader) {
    if run.len() < EMPTY_LINES {
        out.extend(run.drain(..).map(|(at, mark, line)| Line {
            mark,
            at,
            bits: bits(line, reader),
        }));
        return;
    }
    let word = match run.iter().all(|(_, _, l)| l.is_empty()) {
        true => "empty",
        false => "blank",
    };
    out.push(Line {
        mark: run[0].1,
        at: run[0].0,
        bits: vec![Bit::Marker(format!("‹{} {word} lines›", count(run.len())))],
    });
    run.clear();
}

/// One line's text and markers.
fn bits(line: &str, reader: Reader) -> Vec<Bit> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut text = String::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        let marker = match is_mark(c) {
            // The marks on the character before: past MAX_MARKS, how many.
            true => {
                let run = chars[at..].iter().take_while(|o| is_mark(**o)).count();
                text.extend(&chars[at..at + run.min(MAX_MARKS)]);
                at += run;
                stacked(run.saturating_sub(MAX_MARKS))
            }
            false => {
                let end = at + run_of(&chars[at..]);
                let run = &chars[at..end];
                at = end;
                let marker = runs(run, reader);
                if marker.is_none() {
                    text.extend(run);
                }
                marker
            }
        };
        if let Some(m) = marker {
            if !text.is_empty() {
                out.push(Bit::Text(std::mem::take(&mut text)));
            }
            out.push(Bit::Marker(m));
        }
    }
    if !text.is_empty() {
        out.push(Bit::Text(text));
    }
    out
}

/// How many of `chars`, from the first, run together: spaces and tabs,
/// or one character.
fn run_of(chars: &[char]) -> usize {
    let spacing = |c: char| c == ' ' || c == '\t';
    let first = chars[0];
    let same = |o: &&char| match spacing(first) {
        true => spacing(**o),
        false => **o == first,
    };
    chars.iter().take_while(same).count()
}

/// The marker a run of one character, or of spaces and tabs, shows as,
/// if it shows as one: "‹25 tabs›", "‹U+200B›", "‹7,000 × A›".
fn runs(run: &[char], reader: Reader) -> Option<String> {
    let c = run[0];
    let n = run.len();
    let coded = hides(c) || BRACKETS.contains(&c) || (reader == Reader::Shell && mimics(c));
    let code = || format!("U+{:04X}", u32::from(c));
    match (c == ' ' || c == '\t', coded) {
        (true, _) if n >= SPACES => Some(spaces(run)),
        (true, _) => None,
        (false, true) if n == 1 => Some(format!("‹{}›", code())),
        (false, true) => Some(format!("‹{} × {}›", count(n), code())),
        (false, false) if n >= SAME => Some(format!("‹{} × {c}›", count(n))),
        (false, false) => None,
    }
}

/// "‹3 stacked marks›", or nothing for none.
fn stacked(extra: usize) -> Option<String> {
    match extra {
        0 => None,
        1 => Some("‹1 stacked mark›".into()),
        n => Some(format!("‹{} stacked marks›", count(n))),
    }
}

/// "‹15,000 spaces›", "‹25 tabs›", "‹21 spaces and tabs›".
fn spaces(run: &[char]) -> String {
    let what = match (run.contains(&' '), run.contains(&'\t')) {
        (true, true) => "spaces and tabs",
        (false, true) => "tabs",
        _ => "spaces",
    };
    format!("‹{} {what}›", count(run.len()))
}

/// How many lines `text` has.
pub fn lines(text: &str) -> usize {
    text.split('\n').count()
}

/// `n` with its thousands marked: "14,998".
pub fn count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

#[cfg(test)]
#[path = "fold_tests.rs"]
mod tests;
