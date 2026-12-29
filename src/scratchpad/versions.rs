//! What a note holds, and what it held before each change. So a program or
//! another computer that writes a note anew takes nothing from its user, who
//! sees what changed and can bring an earlier version back.

use super::Note;
use super::files::{Attached, Kept};
use crate::model::InstanceId;
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use uuid::Uuid;

/// The most versions a note keeps besides the one it has now, and the most
/// that their texts come to.
pub const MAX_EARLIER: usize = 50;
pub const MAX_EARLIER_BYTES: usize = 1024 * 1024;

/// Who wrote a version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Author {
    /// This computer's user, in the window.
    User,
    /// A program on this computer, through the control API.
    Program,
    /// A paired computer, which sent it.
    Computer { id: InstanceId, name: String },
}

impl Author {
    /// The computer that sent it, if another one did.
    pub fn computer(&self) -> Option<InstanceId> {
        match self {
            Author::Computer { id, .. } => Some(*id),
            _ => None,
        }
    }

    /// The name of that computer.
    pub fn sender(&self) -> Option<&str> {
        match self {
            Author::Computer { name, .. } => Some(name),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    /// Counted from 1. No two versions of a note ever have the same.
    pub number: u32,
    /// Who wrote it, also where its user here brought it back.
    pub by: Author,
    pub at_ms: i64,
    pub note: Note,
    pub files: Vec<Attached>,
    /// Files that came with it made room for newer ones.
    pub files_gone: bool,
    /// The version it is again, for one that its user brought back.
    pub again: Option<u32>,
}

/// A note of this computer's scratchpad.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: Uuid,
    /// The computer that sent it first. It may replace the note, also one
    /// that was edited here since, until it is unpaired.
    pub origin: Option<InstanceId>,
    pub now: Version,
    /// What it held before, the oldest first.
    pub earlier: Vec<Arc<Version>>,
    /// The highest number that a version of it had.
    last: u32,
}

impl Entry {
    pub fn new(by: Author, note: Note, files: Vec<Attached>, at_ms: i64) -> Entry {
        Entry {
            id: Uuid::new_v4(),
            origin: by.computer(),
            now: Version {
                number: 1,
                by,
                at_ms,
                note,
                files,
                files_gone: false,
                again: None,
            },
            earlier: Vec::new(),
            last: 1,
        }
    }

    /// Whether it holds just this, so that saving it is no change.
    pub fn holds(&self, note: &Note, files: &[Attached]) -> bool {
        self.now.note == *note && self.now.files == files
    }

    /// Every version, the oldest first.
    pub fn versions(&self) -> impl DoubleEndedIterator<Item = &Version> {
        let earlier = self.earlier.iter().map(Arc::as_ref);
        earlier.chain(std::iter::once(&self.now))
    }

    pub fn version(&self, number: u32) -> Option<&Version> {
        self.versions().find(|v| v.number == number)
    }

    /// The files of all its versions.
    pub fn files(&self) -> impl Iterator<Item = &Attached> {
        self.versions().flat_map(|v| &v.files)
    }

    /// What it holds from here on, as a version of its own.
    pub fn write(&mut self, by: Author, note: Note, files: Vec<Attached>, at_ms: i64) {
        self.last += 1;
        let now = Version {
            number: self.last,
            by,
            at_ms,
            note,
            files,
            files_gone: false,
            again: None,
        };
        let before = std::mem::replace(&mut self.now, now);
        self.earlier.push(Arc::new(before));
        self.trim();
    }

    /// Brings version `number` back as the newest. It is still by whoever
    /// wrote it: another computer's words never pass for its user's.
    /// Returns false for one that is gone, or of which nothing is left.
    pub fn bring_back(&mut self, number: u32, at_ms: i64) -> bool {
        let old = self.version(number).filter(|v| !v.is_empty());
        let Some(old) = old.cloned() else {
            return false;
        };
        if !self.holds(&old.note, &old.files) {
            self.write(old.by, old.note, old.files, at_ms);
            // The one it is a copy of, if that was brought back itself.
            self.now.again = Some(old.again.unwrap_or(number));
            self.now.files_gone = old.files_gone;
        }
        true
    }

    /// Lets the oldest go past the limits. What its user wrote goes last,
    /// and only as its user writes more: nothing that a program or another
    /// computer sends may push it out.
    fn trim(&mut self) {
        loop {
            let bytes: usize = self.earlier.iter().map(|v| v.note.text.len()).sum();
            if self.earlier.len() <= MAX_EARLIER && bytes <= MAX_EARLIER_BYTES {
                return;
            }
            let other = self.earlier.iter().position(|v| v.by != Author::User);
            match other {
                Some(at) => _ = self.earlier.remove(at),
                None if self.now.by == Author::User => _ = self.earlier.remove(0),
                None => return,
            }
        }
    }

    /// Takes out all that the computer `peer` wrote, which may replace the
    /// note no more. Returns false if nothing is left of it.
    pub fn forget(&mut self, peer: InstanceId) -> bool {
        self.origin = self.origin.filter(|o| *o != peer);
        self.earlier.retain(|v| v.by.computer() != Some(peer));
        if self.now.by.computer() != Some(peer) {
            return true;
        }
        let before = self.earlier.pop();
        match before {
            Some(v) => {
                self.now = Arc::unwrap_or_clone(v);
                true
            }
            None => false,
        }
    }

    /// Takes the files in `kept` off its earlier versions.
    pub fn let_go(&mut self, kept: &Arc<Kept>) {
        let its = |f: &Attached| f.kept.as_ref() == Some(kept);
        for v in &mut self.earlier {
            if v.files.iter().any(its) {
                let v = Arc::make_mut(v);
                v.files.retain(|f| !its(f));
                v.files_gone = true;
            }
        }
    }
}

impl Version {
    /// Whether nothing is left of it: it was files alone, and they made room
    /// for newer ones.
    pub fn is_empty(&self) -> bool {
        self.note.text.is_empty() && self.files.is_empty()
    }

    /// What keeps the files that came with it from another computer.
    fn kept(&self) -> impl Iterator<Item = &Arc<Kept>> {
        self.files.iter().filter_map(|f| f.kept.as_ref())
    }
}

/// The received files that no note of `all` has now, only earlier versions
/// of them, the oldest first. They can make room for newer ones.
pub fn spare(all: &[Entry]) -> Vec<Arc<Kept>> {
    let now = all.iter().flat_map(|e| e.now.kept());
    let mut seen: HashSet<&Path> = now.map(|k| k.path.as_path()).collect();
    let mut earlier: Vec<&Arc<Version>> = all.iter().flat_map(|e| &e.earlier).collect();
    earlier.sort_by_key(|v| v.at_ms);
    let kept = earlier.into_iter().flat_map(|v| v.kept());
    kept.filter(|k| seen.insert(&k.path)).cloned().collect()
}

#[cfg(test)]
#[path = "versions_tests.rs"]
mod tests;
