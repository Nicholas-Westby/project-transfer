//! What an added name is written over: the receiving computer's disk may
//! take it for the same as one it has, as Windows does `README.md` for
//! `readme.md`. The plan has no line for that one, but where only a Mac's
//! disk takes the two for one (`case::match_accents`).

use super::super::clashes::on_disk;
use super::{Read, Was, holds_ignored, later, lost, was, within};
use crate::manifest::{Change, Entry, Kind, Plan};
use std::collections::{BTreeSet, HashMap};

/// What goes for an added name.
#[derive(Debug, Default)]
pub(super) struct Over {
    /// The file or link it replaces, as it is spelled there. A folder that
    /// goes is told by `FolderPreview::replaced`.
    pub(super) old: Option<String>,
    /// See `Found`.
    pub(super) newer: bool,
    pub(super) unproven: bool,
    /// What both held of the two, by either name: its fingerprints.
    pub(super) before: BTreeSet<u64>,
}

/// The names of the receiving computer's copy.
pub(super) struct Names<'a> {
    /// By what its disk makes of them.
    there: HashMap<String, Vec<&'a Entry>>,
    /// The added name that is written over each of these.
    writer: HashMap<&'a str, String>,
}

impl<'a> Names<'a> {
    pub(super) fn of(plan: &Plan, read: &Read<'a>) -> Names<'a> {
        let mut there: HashMap<String, Vec<&Entry>> = HashMap::new();
        let adds = |c: &Change| matches!(c, Change::Add(_));
        if read.dest_os.ignores_case() && plan.changes.iter().any(adds) {
            for e in &read.dst.entries {
                let name = on_disk(&e.rel, read.dest_os);
                there.entry(name).or_default().push(e);
            }
        }
        let writer = HashMap::new();
        Names { there, writer }
    }

    /// The added name that is written over `old`. Additions come first in a
    /// plan, so by a removal's turn all of them are known.
    pub(super) fn writer(&self, old: &str) -> Option<&str> {
        self.writer.get(old).map(String::as_str)
    }

    /// What adding `mine` is written over. It isn't there as it is spelled,
    /// so any name that the disk takes for it is another spelling.
    pub(super) fn under(
        &mut self,
        mine: &Entry,
        read: &Read<'a>,
        seen: &mut HashMap<String, bool>,
    ) -> Option<Over> {
        if self.there.is_empty() {
            return None;
        }
        let mut over = Over::default();
        for &there in self.there.get(&on_disk(&mine.rel, read.dest_os))? {
            match (&mine.kind, &there.kind) {
                // It only gets the new name, with all that is in it.
                (Kind::Dir, Kind::Dir) => {}
                (_, Kind::Dir) => folder(&mut over, there, read, seen),
                _ => {
                    file(&mut over, mine, there, read, seen);
                    self.writer.insert(&there.rel, mine.rel.clone());
                }
            }
        }
        Some(over)
    }
}

/// The folder `there` goes for what is added, with all that is in it.
fn folder(over: &mut Over, there: &Entry, read: &Read, seen: &mut HashMap<String, bool>) {
    for e in within(read.dst, &there.rel) {
        let was = was(read, e, seen);
        over.before.extend(was.held());
        over.newer |= was == Was::Changed;
        over.unproven |= lost(read, e, was, seen);
    }
    over.unproven |= holds_ignored(read.dst, &there.rel);
}

/// `mine` takes the place of the file or link `there`.
fn file(
    over: &mut Over,
    mine: &Entry,
    there: &Entry,
    read: &Read,
    seen: &mut HashMap<String, bool>,
) {
    let by_its_name = Entry {
        rel: there.rel.clone(),
        kind: mine.kind.clone(),
    };
    let mine_was = match was(read, mine, seen) {
        Was::Held(print) => Was::Held(print),
        // The name may be all that this computer changed.
        _ => was(read, &by_its_name, seen),
    };
    let there_was = was(read, there, seen);
    over.newer |= match (&mine.kind, &there.kind) {
        (Kind::File { mtime_ms: here, .. }, Kind::File { mtime_ms, .. }) => {
            later(mine_was, there_was, mtime_ms > here)
        }
        _ => there_was == Was::Changed,
    };
    // Where the two are the same file, nothing goes but a name.
    over.unproven |= mine.kind != there.kind && lost(read, there, there_was, seen);
    let held = [mine_was, there_was].map(Was::held);
    over.before.extend(held.into_iter().flatten());
    if mine.kind != Kind::Dir {
        over.old = Some(there.rel.clone());
    }
}

#[cfg(test)]
#[path = "over_tests.rs"]
mod tests;
