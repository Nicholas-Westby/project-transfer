//! What a proposal's words may be. Each is shown to a person who decides
//! by what they read, so nothing in it may hide from them. No part holds a
//! control character. A name, a reason, an input's name and a type's name
//! are one line, hold nothing that shows nothing (`chars::hides`) and no
//! more than two marks on a character. What runs and a description may
//! have several lines and hold either, which the sheet shows as its code
//! or as how many (`fold`).

use super::chars::{MAX_MARKS, hides, is_mark, odd_space, shows_nothing, stacked, unseen};
use unicode_normalization::UnicodeNormalization;

/// Where it shows in a row of the sheet.
pub const MAX_LABEL_CHARS: usize = 100;
/// One or two sentences, not a letter: the program's words never crowd out
/// the command.
pub const MAX_REASON_CHARS: usize = 300;
/// What a computer with an older version takes in place of a reason.
pub const MAX_NOTE_CHARS: usize = 120;
/// As much as a person can read through before saying yes to it.
pub const MAX_TEXT_BYTES: usize = 16 * 1024;
/// What this computer's user can answer with.
pub const MAX_REPLY_CHARS: usize = 300;
/// How a user likes proposed commands to be made: a page, not a manual, as
/// it goes with every status and into what a program reads.
pub const MAX_PREFERENCES_CHARS: usize = 2000;

/// Every character that ends a line somewhere.
const LINE_ENDS: [char; 7] = [
    '\n', '\r', '\u{0B}', '\u{0C}', '\u{85}', '\u{2028}', '\u{2029}',
];

/// Why `text`, called `what` ("The name"), can't be shown as it is: a
/// control character, a line end other than `\n`, or in what is one line
/// (`lines` false), any line end, a character that hides or marks stacked
/// past MAX_MARKS. Tabs are fine where lines are.
fn hidden(text: &str, what: &str, lines: bool) -> Option<String> {
    if !lines && text.contains(LINE_ENDS) {
        return Some(format!(
            "{what} has a line break in it. Keep it to one line."
        ));
    }
    let bad = text.chars().find(|&c| {
        let end = lines && (c == '\n' || c == '\t');
        let control = c.is_control() && !end;
        let odd_end = lines && LINE_ENDS.contains(&c) && c != '\n';
        control || odd_end || (!lines && hides(c))
    });
    if let Some(c) = bad {
        return Some(format!(
            "{what} has a character that doesn't show, U+{:04X}. Leave out control \
             characters, and characters that show nothing or look like a space and aren't one.",
            u32::from(c)
        ));
    }
    let piled = stacked(text).filter(|_| !lines);
    piled.map(|n| {
        format!(
            "{what} has {n} marks stacked on one character. Keep at most {MAX_MARKS} on any \
             character, such as an accent."
        )
    })
}

/// What is wrong with `text`, called `what` ("The name"), which is to be
/// one line that hides nothing.
pub fn one_line(text: &str, what: &str) -> Option<String> {
    hidden(text, what, false)
}

/// What is wrong with a command's name, if anything.
pub fn label(label: &str) -> Option<String> {
    let label = label.trim();
    if label.is_empty() {
        return Some("The name is empty. Give the command a name.".into());
    }
    long_label(label).or_else(|| hidden(label, "The name", false))
}

/// What is wrong with how long a command's name is, if anything.
pub fn long_label(label: &str) -> Option<String> {
    let long = label.trim().chars().count() > MAX_LABEL_CHARS;
    long.then(|| format!("The name is over {MAX_LABEL_CHARS} characters. Give it a shorter one."))
}

/// A name, or another text on one line, as it is kept: one space between its
/// words and nothing blank round them, so that no two differ by what nobody
/// sees. What is wrong with one is looked for without what goes here.
pub fn tidy_label(label: &str) -> String {
    single_spaced(label.trim())
}

/// `text` with one space between its words. More would set some of them
/// apart from the rest, as if somebody else said them.
pub fn single_spaced(text: &str) -> String {
    let words: Vec<&str> = text.split(' ').filter(|w| !w.is_empty()).collect();
    words.join(" ")
}

/// How long `text` is with each character in its usual form: one sign can
/// stand for a whole sentence, and a few hundred of them fill a sheet.
fn length(text: &str) -> usize {
    text.nfkc().count().max(text.chars().count())
}

/// A command's text as it is kept: line ends made plain, as the editor
/// saves them, and spaces at either end left off.
pub fn tidy_line(line: &str) -> String {
    line.trim().replace("\r\n", "\n")
}

/// How a user likes proposed commands to be made, as it is kept and read
/// on another computer: line ends made plain, without control characters
/// or any that show nothing, and no longer than it may be.
pub fn tidy_preferences(text: &str) -> String {
    let mut one = [0; 4];
    let shows = |c: &char| {
        let c = *c;
        matches!(c, '\n' | '\t') || unseen(c.encode_utf8(&mut one), &[]).is_none()
    };
    let plain: String = text.replace("\r\n", "\n").chars().filter(shows).collect();
    let cut: String = plain.trim().chars().take(MAX_PREFERENCES_CHARS).collect();
    cut.trim_end().to_string()
}

/// What is wrong with a command's text, tidied, if anything.
pub fn line(line: &str) -> Option<String> {
    if line.trim().is_empty() {
        return Some("The command is empty. Give the text it runs.".into());
    }
    if line.len() > MAX_TEXT_BYTES {
        return Some(format!(
            "The command is over {} KiB. Propose a shorter one, such as one that runs a \
             script in the project.",
            MAX_TEXT_BYTES / 1024
        ));
    }
    hidden(line, "The command", true)
}

/// What is wrong with a command's description, if anything.
pub fn description(description: &str) -> Option<String> {
    let most = crate::command_text::MAX_COMMAND_DESCRIPTION_CHARS;
    if description.trim().chars().count() > most {
        return Some(format!(
            "The description is over {most} characters. Give a shorter one."
        ));
    }
    hidden(description.trim(), "The description", true)
}

/// What a change without a reason is told. The sheet shows what changes, so
/// a program that says only that has told its user nothing.
pub const NO_REASON: &str = "Its user reads why you propose this before they decide. Say it in \
    \"reason\", in one or two sentences: why it is needed, not what changes, which they see.";

/// What is wrong with the program's reason, if anything. A change needs one.
pub fn reason(reason: &str, needed: bool) -> Option<String> {
    let reason = reason.trim();
    if reason.is_empty() {
        return needed.then(|| NO_REASON.into());
    }
    if length(reason) > MAX_REASON_CHARS {
        return Some(format!(
            "The reason is over {MAX_REASON_CHARS} characters. Keep it to one or two sentences."
        ));
    }
    hidden(reason, "The reason", false)
}

/// What is wrong with the note of a program on an older version, if
/// anything.
pub fn note(note: &str) -> Option<String> {
    let note = note.trim();
    if length(note) > MAX_NOTE_CHARS {
        return Some(format!(
            "The note is over {MAX_NOTE_CHARS} characters. Keep it to one short line."
        ));
    }
    hidden(note, "The note", false)
}

/// What is wrong with the inputs an item gives types, (variable, type
/// name) each, if anything: more than a command keeps, or a name that
/// can't be one.
pub fn inputs(inputs: &[(String, String)]) -> Option<String> {
    let most = crate::input_types::MAX_TYPED_INPUTS;
    if inputs.len() > most {
        return Some(format!(
            "It gives types to {} inputs, and a command has at most {most}.",
            inputs.len()
        ));
    }
    inputs.iter().find_map(|(var, name)| {
        let long = var.chars().count() > MAX_LABEL_CHARS || name.chars().count() > MAX_LABEL_CHARS;
        match long {
            true => Some(format!(
                "An input's name or type is over {MAX_LABEL_CHARS} characters. No input or \
                 type has a name that long."
            )),
            false => hidden(var, "An input's name", false)
                .or_else(|| hidden(name, "A type's name", false)),
        }
    })
}

/// A reply as it travels and as the computer that proposed takes it in:
/// on one line, without what can't be shown, and no longer than the field
/// takes. Both computers hold it to this, as either may be changed.
pub fn tidy_reply(reply: &str) -> String {
    tidy(reply, MAX_REPLY_CHARS)
}

/// `text` from another computer, made fit to show and keep here: on one
/// line, without control characters, what shows nothing or marks past
/// MAX_MARKS on a character, and at most `most` characters long. It never
/// reads more of it than that takes.
pub fn tidy(text: &str, most: usize) -> String {
    let spaced = text.chars().map(
        |c| match LINE_ENDS.contains(&c) || c == '\t' || odd_space(c) {
            true => ' ',
            false => c,
        },
    );
    let mut marks = 0;
    let unpiled = move |c: &char| {
        marks = if is_mark(*c) { marks + 1 } else { 0 };
        marks <= MAX_MARKS
    };
    let kept: String = spaced
        .filter(|&c| !c.is_control() && !shows_nothing(c))
        .filter(unpiled)
        .take(most)
        .collect();
    kept.trim().to_string()
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
