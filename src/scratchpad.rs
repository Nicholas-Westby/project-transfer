//! Scratchpad entries are local session data. A paired computer may send a
//! new note and replace one that it sent. It never chooses a note's id,
//! reads one or replaces any other.
use crate::model::InstanceId;
use files::Attached;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

pub mod files;
pub mod links;
mod versions;
pub use versions::{Author, Entry, MAX_EARLIER, Version, spare};

pub const MAX_BYTES: usize = 64 * 1024;
pub const MAX_NOTES: usize = 32;
/// Why all notes are not cleared: they are not the ones the question was
/// about.
pub const CHANGED: &str = "The notes changed. Review them before clearing them all.";
/// The same of one note.
pub const NOTE_CHANGED: &str = "The note changed. Review it before clearing it.";
pub const MAX_NAME_CHARS: usize = 80;

#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub name: String,
    pub text: String,
}

/// Why a line of a note can't be kept, with `place` for where it is.
fn fault(line: &str, place: &str, kept: &[char]) -> Option<String> {
    use crate::proposals::{MAX_MARKS, stacked, unseen};
    if let Some(c) = unseen(line, kept) {
        return Some(format!(
            "{place} has a character that doesn't show, U+{:04X}. Remove it.",
            u32::from(c)
        ));
    }
    stacked(line).map(|n| {
        format!(
            "{place} has {n} marks stacked on one character. Keep at most {MAX_MARKS} on \
             any character, such as an accent."
        )
    })
}

impl Note {
    /// The note as it is kept, or what to change in it. The window, the
    /// control API and the computer a copy goes to all hold a note to this:
    /// a note's field draws nothing for a character that shows nothing, so
    /// with one in it Copy text would give more than its user had read.
    pub fn checked(self) -> Result<Self, String> {
        self.checked_with(false)
    }

    /// The same for a note that may have `files` with it, which can do
    /// without a text.
    pub fn checked_with(mut self, files: bool) -> Result<Self, String> {
        // A frame from another computer can be far larger than a note, so
        // bound the work before the text is read through.
        if self.name.len() > 4 * MAX_NAME_CHARS || self.text.len() > 2 * MAX_BYTES {
            return Err(format!(
                "Use at most {MAX_NAME_CHARS} characters for the name and 64 KiB for the text."
            ));
        }
        // A program on Windows ends its lines with CR LF. The field shows
        // nothing for the CR, and a paste into it has none.
        if self.text.contains('\r') {
            self.text = self.text.replace("\r\n", "\n");
        }
        // Every character that ends a line somewhere.
        if self.name.contains([
            '\n', '\r', '\u{0B}', '\u{0C}', '\u{85}', '\u{2028}', '\u{2029}',
        ]) {
            return Err("Keep the note name to one line.".into());
        }
        // One plain space between its words: a name padded out with blanks
        // wraps in a list, and its end then reads as a row of its own.
        self.name = self.name.split_whitespace().collect::<Vec<_>>().join(" ");
        if !crate::proposals::shows(&self.name) {
            return Err("Give the note a name.".into());
        }
        if self.name.chars().count() > MAX_NAME_CHARS {
            return Err(format!(
                "Keep the note name to {MAX_NAME_CHARS} characters or fewer."
            ));
        }
        if let Some(why) = fault(&self.name, "The note name", &[]) {
            return Err(why);
        }
        if self.text.is_empty() && !files {
            return Err("Enter the note's text.".into());
        }
        if self.text.len() > MAX_BYTES {
            return Err("Shorten the note's text to 64 KiB or less.".into());
        }
        let lines = self.text.split('\n').enumerate();
        let bad =
            lines.map(|(i, line)| fault(line, &format!("Line {} of the note", i + 1), &['\t']));
        match bad.flatten().next() {
            Some(why) => Err(why),
            None => Ok(self),
        }
    }

    /// The note, with the name of the first of its files if it has none.
    pub fn named_for(mut self, files: &[Attached]) -> Note {
        if let Some(first) = files.first()
            && self.name.trim().is_empty()
        {
            self.name = first.name.chars().take(MAX_NAME_CHARS).collect();
            self.name = self.without_hidden().name;
        }
        self
    }

    /// Whether the note holds a character `without_hidden` takes out.
    pub fn hides(&self) -> bool {
        use crate::proposals::unseen;
        unseen(&self.name, &[]).is_some() || unseen(&self.text, &['\n', '\t']).is_some()
    }

    /// The note without the characters that don't show, which whoever
    /// reads the note can't find to remove by hand.
    pub fn without_hidden(&self) -> Note {
        let shown = |text: &str, kept: &[char]| -> String {
            let mut one = [0; 4];
            let seen = |c: &char| crate::proposals::unseen(c.encode_utf8(&mut one), kept).is_none();
            text.chars().filter(seen).collect()
        };
        Note {
            name: shown(&self.name, &[]),
            text: shown(&self.text.replace("\r\n", "\n"), &['\n', '\t']),
        }
    }
}

/// Local edits from the window. Sending always sends the displayed text.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Save(Option<Uuid>, Note, Vec<Attached>),
    /// Has the note hold again what it held in the version of that number.
    BringBack(Uuid, u32),
    /// The version is the one that its user read.
    Clear(Uuid, u32),
    /// Only the notes shown when the window asked for confirmation.
    ClearAll(std::sync::Arc<Vec<Entry>>),
    Send(InstanceId, Note, Vec<Attached>),
    /// Copies of a note's files, for a folder its user chose.
    CopyFiles(Vec<Attached>, PathBuf),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Done {
    /// With the number of the version that is the newest now.
    Saved(Uuid, u32),
    Cleared,
    /// The note's id on the other computer, and how many links in its
    /// folders stayed behind.
    Sent(Uuid, u64),
    /// How many files were saved, and in which folder.
    Copied(u64, PathBuf),
    /// Its user stopped the sending of the files.
    Stopped,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Delivery {
    Received(Uuid),
    Disabled,
    Invalid,
    Full,
    Later(u64),
    /// Why its files can't be kept. Only for a note that came with some, so
    /// no older version hears it.
    Refused(String),
    /// The note to replace is gone, or is none that the asking computer
    /// sent: it isn't told which. Only for one that asked to replace a note,
    /// which no older version does.
    Missing,
}

#[cfg(test)]
#[path = "scratchpad_tests.rs"]
mod tests;
