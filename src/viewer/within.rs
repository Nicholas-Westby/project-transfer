//! What differs within two lines that face each other, word by word: the
//! stretches that a person would call changed, and nothing of what stays
//! the same between them.

use similar::{Algorithm, DiffTag, capture_diff_slices_deadline};
use std::collections::HashMap;
use std::ops::Range;
use std::time::Instant;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

/// Where two lines differ, in bytes of each. What is between two stretches
/// is the same text in both. One of the lines may have nothing at a stretch.
pub type Stretch = [Range<usize>; 2];

/// A word this long is told apart by its letters, as only a few of a hash
/// or a long name may differ.
const LONG: usize = 16;
/// Two lines that share less than one part in this many of what they show
/// have nothing worth marking: all of both is new.
const LITTLE: usize = 5;

const JOINER: char = '\u{200D}';

/// A word of a line, or what stands by itself between two: where it starts,
/// and its number in `Words`.
#[derive(Clone, Copy, Debug)]
pub struct Word {
    pub at: usize,
    pub id: u32,
}

/// Numbers the words of two copies, so that comparing two takes one step.
#[derive(Default)]
pub struct Words<'a>(HashMap<&'a str, u32>);

impl<'a> Words<'a> {
    /// The words of `line` from `from` to `to`, in order. All of the line
    /// between these is in them.
    pub fn of(&mut self, line: &'a str, from: usize, to: usize) -> Vec<Word> {
        let mut words = Vec::new();
        let mut at = from;
        let mut add = |at: usize, end: usize| {
            let id = self.number(&line[at..end]);
            words.push(Word { at, id });
        };
        let mut before = None;
        for (i, c) in line[from..to].char_indices() {
            if before.is_some_and(|b| !joins(b, c)) {
                add(at, from + i);
                at = from + i;
            }
            before = Some(c);
        }
        if at < to {
            add(at, to);
        }
        words
    }

    pub fn number(&mut self, word: &'a str) -> u32 {
        let next = self.0.len() as u32;
        *self.0.entry(word).or_insert(next)
    }
}

/// Whether `b` goes on with the word that `a` is in.
fn joins(a: char, b: char) -> bool {
    if a.is_ascii() && b.is_ascii() {
        return (in_word(a) && in_word(b)) || in_operator(a, b);
    }
    one_sign(a, b) || (letter(a) && letter(b))
}

/// Whether `a` and `b` belong to one operator, such as != or ->. The font
/// draws most of these as one sign, and half of it marked says nothing.
fn in_operator(a: char, b: char) -> bool {
    match b {
        '=' => "=!<>+-*/%&|^~:?".contains(a),
        '>' => "=-<|~/".contains(a),
        '-' | '|' | '~' | '/' | '!' => a == '<',
        _ => false,
    }
}

/// Whether `b` is drawn as a part of what `a` is in, such as an accent, or
/// one of the people who are one emoji together.
fn one_sign(a: char, b: char) -> bool {
    if b.is_ascii() {
        return false;
    }
    let tone = ('\u{1F3FB}'..='\u{1F3FF}').contains(&b);
    is_mark(b) || tone || b == JOINER || a == JOINER || (of_flag(a) && of_flag(b))
}

/// Whether `c` is one of the two letters of a flag.
fn of_flag(c: char) -> bool {
    ('\u{1F1E6}'..='\u{1F1FF}').contains(&c)
}

/// The first sign of `text`: a letter with its accents, a flag, or people who
/// are one emoji together. Nothing of it stands by itself.
pub fn first_sign(text: &str) -> &str {
    // As it is nearly everywhere in most texts.
    if matches!(text.as_bytes(), [a, b, ..] if a.is_ascii() && b.is_ascii()) {
        return &text[..1];
    }
    let mut chars = text.char_indices();
    let mut before = chars.next().map_or(' ', |(_, c)| c);
    // The letter after a flag's two is the next flag's.
    let mut half = of_flag(before);
    for (i, c) in chars {
        let next = of_flag(c) && !std::mem::take(&mut half);
        if next || !one_sign(before, c) {
            return &text[..i];
        }
        before = c;
    }
    text
}

fn in_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Whether `c` is part of a word that blanks set apart. Some languages have
/// none between their words, and one letter changed isn't the sentence.
pub fn letter(c: char) -> bool {
    let unspaced = matches!(c,
        '\u{E00}'..='\u{109F}' | '\u{1780}'..='\u{17FF}' | '\u{2E80}'..='\u{9FFF}'
        | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{3FFFF}');
    in_word(c) || (!c.is_ascii() && !unspaced && (c.is_alphanumeric() || is_mark(c)))
}

fn is_mark(c: char) -> bool {
    c.general_category_group() == GeneralCategoryGroup::Mark
}

/// How many bytes two lines have in common at their start and at their end,
/// in whole words.
fn shared(a: &str, b: &str) -> (usize, usize) {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    let same = |(p, q): &(&u8, &u8)| p == q;
    let mut start = x.iter().zip(y).take_while(same).count();
    while !(edge(a, start) && edge(b, start)) {
        start -= 1;
    }
    let rest = x[start..].iter().rev().zip(y[start..].iter().rev());
    let mut end = rest.take_while(same).count();
    while !(edge(a, a.len() - end) && edge(b, b.len() - end)) {
        end -= 1;
    }
    (start, end)
}

/// Whether a word ends at `at`, or the line does.
fn edge(line: &str, at: usize) -> bool {
    if !line.is_char_boundary(at) {
        return false;
    }
    let before = line[..at].chars().next_back();
    let after = line[at..].chars().next();
    !before.zip(after).is_some_and(|(a, b)| joins(a, b))
}

/// Where `a` and `b` differ, in order. Empty where they share so little that
/// all of both is changed. Past `by` it settles for one stretch, between
/// what they share at their start and at their end.
pub fn stretches<'a>(a: &'a str, b: &'a str, words: &mut Words<'a>, by: Instant) -> Box<[Stretch]> {
    let (start, end) = shared(a, b);
    let middle = [start..a.len() - end, start..b.len() - end];
    let mut out = match middle.iter().any(Range::is_empty) || Instant::now() >= by {
        true => vec![middle],
        false => by_words([a, b], middle, words, by),
    };
    out.iter_mut().for_each(|s| by_letters([a, b], s));
    out.retain(|s| s.iter().any(|r| !r.is_empty()));
    let seen = |t: &str| t.bytes().filter(|b| !b.is_ascii_whitespace()).count();
    let most = seen(a).max(seen(b));
    let changed: usize = out.iter().map(|s| seen(&a[s[0].clone()])).sum();
    if (seen(a) - changed) * LITTLE < most {
        return Box::default();
    }
    out.into()
}

fn by_words<'a>(
    lines: [&'a str; 2],
    middle: Stretch,
    words: &mut Words<'a>,
    by: Instant,
) -> Vec<Stretch> {
    // One blank between two words is left out. As a word, those of "second
    // evening" and "evening in a heatwave" would match, and "evening" be new.
    // More of them set apart what they are between, as in a table.
    let all = [0, 1].map(|i| {
        let (line, to) = (lines[i], middle[i].end);
        let all = words.of(line, middle[i].start, to);
        let ends: Vec<usize> = all.iter().skip(1).map(|w| w.at).chain([to]).collect();
        let whole = all.into_iter().zip(ends).map(|(w, end)| (w.id, w.at..end));
        let blank = |at: usize| line[at..].starts_with(char::is_whitespace);
        let alone = |r: &Range<usize>| {
            let before = line[..r.start].ends_with(char::is_whitespace);
            &line[r.clone()] == " " && !before && !blank(r.end)
        };
        whole.filter(|(_, r)| !alone(r)).collect::<Vec<_>>()
    });
    let ids = [0, 1].map(|i| all[i].iter().map(|w| w.0).collect::<Vec<_>>());
    let ops = capture_diff_slices_deadline(Algorithm::Myers, &ids[0], &ids[1], Some(by));
    let same = ops.into_iter().filter_map(|op| match op.as_tag_tuple() {
        (DiffTag::Equal, old, new) => Some(old.zip(new)),
        _ => None,
    });
    let mut out: Vec<Stretch> = Vec::new();
    // Where the last word that is in both ends.
    let mut from = [0, 1].map(|i| middle[i].start);
    let ends = [0, 1].map(|i| middle[i].end..middle[i].end);
    let both = same
        .flatten()
        .map(|(a, b)| [all[0][a].1.clone(), all[1][b].1.clone()]);
    for word in both.chain([ends]) {
        let between = [0, 1].map(|i| from[i]..word[i].start);
        from = word.map(|w| w.end);
        let Some(change) = without_shared_blanks(lines, between) else {
            continue;
        };
        out.push(change);
        // One that grew can take in the one before it.
        while let [.., before, last] = &out[..]
            && one(lines[0], before, last)
        {
            let whole = [0, 1].map(|i| before[i].start..last[i].end);
            out.truncate(out.len() - 2);
            out.push(whole);
        }
    }
    out
}

/// What differs between two words that are in both lines, but for the blanks
/// at its ends that both have. None where nothing does.
fn without_shared_blanks(lines: [&str; 2], between: Stretch) -> Option<Stretch> {
    let [a, b] = [0, 1].map(|i| &lines[i][between[i].clone()]);
    if a == b {
        return None;
    }
    let blank = |(x, y): &(char, char)| x == y && x.is_whitespace();
    let wide = |both: (char, char)| both.0.len_utf8();
    let start: usize = a.chars().zip(b.chars()).take_while(blank).map(wide).sum();
    let rest = a[start..].chars().rev().zip(b[start..].chars().rev());
    let end: usize = rest.take_while(blank).map(wide).sum();
    Some(between.map(|r| r.start + start..r.end - end))
}

/// Whether two stretches read as one change: what is between them is short,
/// and the same by chance.
fn one(a: &str, before: &Stretch, after: &Stretch) -> bool {
    let between = &a[before[0].end..after[0].start];
    let size = |s: &Stretch| s[0].len().max(s[1].len());
    2 * between.trim().len() <= size(before).min(size(after)) && between.contains(letter)
}

/// Leaves out of a stretch the letters its ends share, if it is one long
/// word in both lines and most of it is the same.
fn by_letters(lines: [&str; 2], s: &mut Stretch) {
    let [a, b] = [0, 1].map(|i| &lines[i][s[i].clone()]);
    let whole = |t: &str| t.chars().count() >= LONG && t.chars().all(letter);
    if !whole(a) || !whole(b) {
        return;
    }
    let same = |(x, y): &(char, char)| x == y;
    let start: usize = a
        .chars()
        .zip(b.chars())
        .take_while(same)
        .map(|(c, _)| c.len_utf8())
        .sum();
    let rest = a[start..].chars().rev().zip(b[start..].chars().rev());
    let end: usize = rest.take_while(same).map(|(c, _)| c.len_utf8()).sum();
    if 2 * (start + end) >= a.len().max(b.len()) {
        *s = [0, 1].map(|i| s[i].start + start..s[i].end - end);
    }
}

#[cfg(test)]
#[path = "within_tests.rs"]
mod tests;
