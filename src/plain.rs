//! Names another computer chose, made plain where this computer takes them
//! in. Any device on the network can announce a name, and a paired computer
//! may be changed to send anything. Its names stand in sentences and beside
//! its own words, where a character that shows nothing or turns the text
//! around could make one name pass for another, or for words of this app's.
//! This computer's own names stay as its user typed them.

use crate::proposals::{MAX_LABEL_CHARS, long_label, tidy};
use unicode_normalization::UnicodeNormalization;
use uuid::Uuid;

/// The most characters kept of a name another computer chose: as many as
/// a command's name in a proposal may have.
pub const MAX_NAME_CHARS: usize = MAX_LABEL_CHARS;

/// What the app calls a computer in its own words, where a computer's
/// name could stand as well: "Only on this computer" beside "Only on
/// Desk", or "No computer may compare" beside "Desk may compare".
const OWN_WORDS: [&str; 3] = ["This computer", "The other computer", "No computer"];

/// What the app calls a computer it has no name for, before the start of
/// that computer's id (`or_unnamed`).
const UNNAMED: &str = "Unnamed computer";

/// How the app tells of a program on this computer, where a computer's name
/// could stand as well: "A program replaced this note".
const PROGRAM: &str = "A program";

/// Whether `name` reads as the app's own words for a computer, so that
/// one called by it would pass for another computer, or for none. A full
/// stop after the words, or brackets around them, makes them no other
/// words, so what is neither a letter nor a digit counts as a space.
pub fn own_words(name: &str) -> bool {
    let spaced = |c: char| if c.is_alphanumeric() { c } else { ' ' };
    let bare: String = name.chars().map(spaced).collect();
    let alike =
        |own: &&str| crate::proposals::alike(name, own) || crate::proposals::alike(&bare, own);
    // Whatever follows these two words: the app puts the start of an id
    // there, and a name with another computer's would pass for that one.
    let start: Vec<&str> = bare.split_whitespace().take(2).collect();
    let start = start.join(" ");
    let starts = |own: &&str| crate::proposals::alike(&start, own);
    OWN_WORDS.iter().any(alike) || [UNNAMED, PROGRAM].iter().any(starts)
}

/// Why this computer's user can't call it `name`, or None where they can.
/// Other computers would show the start of a long one only, and the
/// computer under its id instead of the app's own words (`computer`).
pub fn refused(name: &str) -> Option<String> {
    let own = || {
        format!(
            "\"{name}\" reads as the app's own words, so other computers could not tell \
             this one by it. Enter another name."
        )
    };
    long_label(name).or_else(|| own_words(&self::name(name)).then(own))
}

/// A computer's name as this one keeps it. One that reads as the app's
/// own words for a computer is no name to tell it by.
pub fn computer(name: &str, id: Uuid) -> String {
    match own_words(&self::name(name)) {
        true => or_unnamed("", "computer", id),
        false => or_unnamed(name, "computer", id),
    }
}

/// A project's name as this computer keeps it.
pub fn project(name: &str, id: Uuid) -> String {
    or_unnamed(name, "project", id)
}

/// A folder's name as this computer keeps it.
pub fn folder(name: &str, id: Uuid) -> String {
    or_unnamed(name, "folder", id)
}

/// A command's name as this computer keeps it.
pub fn command(label: &str, id: Uuid) -> String {
    or_unnamed(label, "command", id)
}

/// A command group's name as this computer reads it. It has one space
/// between its words too, as an edit has to give it (`groups::resolve`).
pub fn group(name: &str) -> String {
    crate::proposals::tidy_label(&self::name(name))
}

/// The names of a command group and of the ones it is in, each as `group`
/// has it.
pub fn groups(way: &str) -> String {
    // More than there are levels, as a name can hold the sign itself.
    let most = 4 * crate::model::outline::LEVELS;
    let names = crate::model::groups::parts(way).take(most).map(group);
    names.collect::<Vec<_>>().join(crate::model::outline::INTO)
}

/// `name` on one line, without control characters or any that show
/// nothing or steer the text around them, odd spaces as plain ones, and
/// at most `MAX_NAME_CHARS` long.
pub fn name(name: &str) -> String {
    tidy(name, MAX_NAME_CHARS)
}

/// `text` as one line that hides nothing, for a path either computer
/// lists: a name on a disk may hold a line break, or a mark that turns the
/// text around, and the line would then read as two, or as another path.
/// Such a character is given as its code, the way Rust writes it. All
/// else stays as it is, a backslash too, so that a name reads as it is on
/// the disk: the line tells where a path ends and hides nothing, and the
/// lists a program reads have every name as it is.
pub fn line(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut one = [0; 4];
    for c in text.chars() {
        match c {
            c if crate::proposals::unseen(c.encode_utf8(&mut one), &[]).is_some() => {
                shown.push_str(&format!("\\u{{{:x}}}", u32::from(c)));
            }
            c => shown.push(c),
        }
    }
    shown
}

/// `s` with what a Mac's disk makes nothing of in a name taken out: its
/// case, whether an accent is a part of its letter or follows it, and what
/// else is gone in capitals, as "ß" and "ss" are one there.
pub fn fold(s: &str) -> String {
    if s.is_ascii() {
        return s.to_ascii_lowercase();
    }
    let mut folded = String::with_capacity(s.len());
    for c in s.nfd() {
        let there_and_back = c.to_lowercase().flat_map(char::to_uppercase);
        match c {
            // An "I" in capitals, and yet no "i" to such a disk.
            '\u{131}' => folded.push(c),
            _ => folded.extend(there_and_back.flat_map(char::to_lowercase)),
        }
    }
    folded.nfc().collect()
}

/// `s` as names are told apart by, and found by: whatever its case, and
/// whether an accent is a part of its letter, as in what is typed, or a
/// sign after it, as in a name that comes from a Mac's disk.
pub fn caseless(s: &str) -> String {
    match s.is_ascii() {
        true => s.to_ascii_lowercase(),
        false => s.to_lowercase().nfc().collect(),
    }
}

/// Whether two names read the same: case, spaces at either end and what
/// `name` leaves out aside, so a name kept from before still matches the
/// same name made plain. A name that shows nothing matches none.
pub fn same(a: &str, b: &str) -> bool {
    let (a, b) = (name(a), name(b));
    !a.is_empty() && caseless(&a) == caseless(&b)
}

/// Whether `given` names the thing called `name` with id `id`: by the id,
/// or by the name as it reads, whatever its case. What reads as an id is
/// taken as one and nothing else, so a command another computer names
/// after this one's id never answers to it.
pub fn names(given: &str, name: &str, id: Uuid) -> bool {
    let given = given.trim();
    match Uuid::parse_str(given) {
        Ok(asked) => asked == id,
        Err(_) => same(given, name),
    }
}

/// `raw` made plain, or when nothing of it shows, what it names and the
/// start of its id, which keeps two such apart.
fn or_unnamed(raw: &str, what: &str, id: Uuid) -> String {
    let plain = name(raw);
    if !plain.is_empty() {
        return plain;
    }
    let start: String = id.simple().to_string().chars().take(8).collect();
    format!("Unnamed {what} {start}")
}

/// `name` to stand in a text as code. Were one of its characters the mark
/// of code, the rest of it would read as the app's own words.
pub fn code(name: &str) -> String {
    format!("`{}`", name.replace('`', "'"))
}

#[cfg(test)]
#[path = "plain_tests.rs"]
mod tests;
