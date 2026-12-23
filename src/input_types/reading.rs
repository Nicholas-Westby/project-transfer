//! A value from another computer as a program that reads text in this
//! computer's code page gets it (`crate::code_page`). Such a program
//! splits its arguments by what it got, so a full-width quote in a value
//! does to it what a plain one does, and it opens the path it got, so a
//! path of full-width dots and slashes leads out of the folder its type
//! kept the value in. The value is held to both readings.

use super::{BATCH, InputType};
use crate::code_page::{Fit, Reading, named, parts, plain, powershell_space};
use std::path::Path;

fn quote(c: char) -> String {
    format!(
        "can't hold {}: the computer that runs this command has Windows, where some programs \
         get a double quote in its place, and with it the value in pieces. Leave it out. For \
         text that needs it, the command can take a file instead.",
        named(c)
    )
}

fn backslash(c: char) -> String {
    format!(
        "can't end with {}: the computer that runs this command has Windows, where some \
         programs get a backslash in its place, and with it the value joined to the argument \
         after it. Leave it out.",
        named(c)
    )
}

fn split(c: char, at: char) -> String {
    format!(
        "can't hold {}: the computer that runs this command has Windows, where some programs \
         get {} in its place, and with it the value in two pieces. Leave it out.",
        named(c),
        plain(at)
    )
}

fn batch(c: char, read: char) -> String {
    format!(
        "can't hold {}: the computer that runs this command has Windows, where some programs \
         get {} in its place, and a `.cmd` or `.bat` file they hand it on to would read it as \
         an instruction, not as text. Leave it out. For text that needs it, the command can \
         take a file instead.",
        named(c),
        plain(read)
    )
}

/// Why `value`, which the rules for a value from another computer let
/// through as it is, can't go to a command on this computer as such a
/// program would get it, in a sentence that starts with its input's
/// `label`. A value that doesn't fit its type as it is says nothing
/// here: the type's own words for that come first.
pub(super) fn refusal(
    fit: Fit,
    label: &str,
    kind: &InputType,
    value: &str,
    folder: Option<&Path>,
) -> Option<String> {
    let reading = Reading::by(value, fit)?;
    if let Some(c) = reading.becomes(|to| to == '"') {
        return Some(format!("{label} {}", quote(c)));
    }
    let became = |c: char| reading.fits.iter().find(|(from, _)| *from == c);
    let last = value.chars().last().and_then(became);
    if let Some((c, _)) = last.filter(|(_, to)| *to == '\\') {
        return Some(format!("{label} {}", backslash(*c)));
    }
    // Without white space of its own, a value gets no quotes from
    // PowerShell to hold it together.
    let apart = || reading.fits.iter().find(|(_, to)| parts(*to));
    if let Some((c, at)) = apart().filter(|_| !value.chars().any(powershell_space)) {
        return Some(format!("{label} {}", split(*c, *at)));
    }
    let mut fits = reading.fits.iter();
    if let Some((c, read)) = fits.find(|(_, to)| BATCH.contains(to)) {
        return Some(format!("{label} {}", batch(*c, *read)));
    }
    if kind.check(value, folder).is_err() {
        return None;
    }
    let why = kind.check(&reading.text, folder).err()?;
    let those = match reading.fits.len() {
        1 => "that character",
        _ => "those characters",
    };
    Some(format!(
        "{label}, as some programs on the computer that runs this command get it, {why} \
         Windows hands them {}. Leave {those} out.",
        reading.said()
    ))
}

#[cfg(test)]
#[path = "reading_tests.rs"]
mod tests;
