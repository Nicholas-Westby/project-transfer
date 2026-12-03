//! Changes that would overwrite or remove what the receiving computer
//! changed since the two computers' last transfer, which the preview
//! leaves unticked, and what both held of each file a change touches,
//! which a file left as it was keeps in the next baseline.

use super::baseline::Baseline;
use crate::ignore_rules::Matcher;
use crate::manifest::{Change, Entry, Kind, Manifest, Plan};
use std::collections::{BTreeSet, HashMap};

/// What the comparison read, as `find` needs it.
pub(super) struct Read<'a> {
    /// The receiving computer's copy of the folder.
    pub(super) dst: &'a Manifest,
    /// What both held when their last transfer ended, if either kept it.
    pub(super) both: Option<&'a Baseline>,
    /// With "Send everything", the usual ignore list: what it leaves out
    /// never moved between them, so nothing records it.
    pub(super) usual: Option<&'a Matcher>,
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Found {
    /// See `FolderPreview::newer`.
    pub(super) newer: BTreeSet<String>,
    /// See `FolderPreview::before`.
    pub(super) before: Vec<(String, u64)>,
}

/// What the record of the last transfer says of one copy of a file.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Was {
    /// Nothing says: there is no record, it is not a file, or the record
    /// leaves its path out.
    Unknown,
    /// Both held it as it is now: its fingerprint.
    Held(u64),
    /// Changed or added since.
    Changed,
}

/// A change counts as newer on the receiving computer when its copy there
/// changed since the last transfer while the sending computer's didn't,
/// or when both did, or nothing records either, and the receiving copy's
/// time is later. Only that time is known without a record, so a removal
/// then never counts. Adding a file, or fixing a time, loses nothing.
/// Neither do a repository's own files under `.git`, which change with
/// every commit and only make sense together.
pub(super) fn find(plan: &Plan, read: &Read) -> Found {
    let mut seen = HashMap::new();
    let mut check = |e: &Entry| was(read, e, &mut seen);
    let mut found = Found::default();
    for c in &plan.changes {
        let rel = c.rel();
        let mine = match c {
            Change::Add(e) | Change::TimestampOnly(e) => Some(e),
            Change::Update { entry, .. } | Change::Replace { entry } => Some(entry),
            Change::RemoveFile(_) | Change::RemoveDir { .. } => None,
        };
        let theirs: Vec<&Entry> = match c {
            Change::Add(_) => Vec::new(),
            Change::Update { .. } | Change::TimestampOnly(_) | Change::RemoveFile(_) => {
                at(read.dst, rel).into_iter().collect()
            }
            Change::Replace { .. } | Change::RemoveDir { .. } => within(read.dst, rel).collect(),
        };
        let mine_was = mine.map_or(Was::Unknown, &mut check);
        let theirs_was: Vec<Was> = theirs.iter().map(|&e| check(e)).collect();
        let touched = mine.into_iter().zip([mine_was]);
        for (e, w) in touched.chain(theirs.into_iter().zip(theirs_was.iter().copied())) {
            if let Was::Held(fp) = w {
                found.before.push((e.rel.clone(), fp));
            }
        }
        let newer = match c {
            Change::Add(_) | Change::TimestampOnly(_) => false,
            Change::Update { dest_newer, .. } => match (mine_was, theirs_was.first()) {
                (_, Some(Was::Held(_))) => false,
                (Was::Held(_), Some(Was::Changed)) => true,
                _ => *dest_newer,
            },
            Change::Replace { .. } | Change::RemoveFile(_) | Change::RemoveDir { .. } => {
                theirs_was.contains(&Was::Changed)
            }
        };
        if newer && !rel.split('/').any(|part| part == ".git") {
            found.newer.insert(rel.to_string());
        }
    }
    found
}

fn was(read: &Read, e: &Entry, seen: &mut HashMap<String, bool>) -> Was {
    let (Some(both), Kind::File { size, mtime_ms, .. }) = (read.both, &e.kind) else {
        return Was::Unknown;
    };
    if read
        .usual
        .is_some_and(|u| u.leaves_out_with(&e.rel, false, seen))
    {
        return Was::Unknown;
    }
    match both.fingerprint_of(&e.rel, *size, *mtime_ms) {
        Some(fp) => Was::Held(fp),
        None => Was::Changed,
    }
}

/// `m`'s entry at `rel`; its entries are sorted by path.
fn at<'m>(m: &'m Manifest, rel: &str) -> Option<&'m Entry> {
    let i = m.entries.binary_search_by(|e| e.rel.as_str().cmp(rel));
    i.ok().map(|i| &m.entries[i])
}

/// `m`'s entry at `rel` and everything inside it. Names such as `rel.txt`
/// sort between the two, so the inside is looked up on its own.
fn within<'m>(m: &'m Manifest, rel: &str) -> impl Iterator<Item = &'m Entry> {
    let prefix = format!("{rel}/");
    let start = m
        .entries
        .partition_point(|e| e.rel.as_str() < prefix.as_str());
    let inside = m.entries[start..]
        .iter()
        .take_while(move |e| e.rel.starts_with(&prefix));
    at(m, rel).into_iter().chain(inside)
}

#[cfg(test)]
#[path = "newer_tests.rs"]
mod tests;
