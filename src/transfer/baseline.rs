//! What both computers held when their last transfer ended: each file
//! they had alike, by path, size and modified time, and each link by
//! path and target. Sync compares each side's files with it to tell
//! which side changed, added or removed one. A file's time can't tell
//! that: copying or unpacking a file keeps its old time, and the two
//! computers' clocks need not agree.

use super::preview::{FolderPreview, under_any};
use crate::ignore_rules::Matcher;
use crate::manifest::{Change, Entry, Kind, Manifest};
use std::collections::{HashMap, HashSet};

mod marks;

pub(super) use marks::{is_mark, twice};

/// One folder's files as both computers held them when their last
/// transfer ended.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Baseline(HashSet<u64>);

impl Baseline {
    /// Whether both computers held `rel` at this size and time.
    pub fn holds(&self, rel: &str, size: u64, mtime_ms: i64) -> bool {
        self.fingerprint_of(rel, size, mtime_ms).is_some()
    }

    /// The file's fingerprint, if both computers held it.
    pub fn fingerprint_of(&self, rel: &str, size: u64, mtime_ms: i64) -> Option<u64> {
        let fp = fingerprint(rel, size, mtime_ms);
        self.0.contains(&fp).then_some(fp)
    }

    /// The link's fingerprint, if both computers held it with this
    /// target. A record from a version that kept no links holds none,
    /// so a missing one doesn't say that the link changed.
    pub fn link_fingerprint_of(&self, rel: &str, target: &str) -> Option<u64> {
        let fp = link_fingerprint(rel, target);
        self.0.contains(&fp).then_some(fp)
    }

    /// The fingerprint that says so, if both computers held `rel` as a
    /// program. A record from a version that kept none holds none.
    pub(super) fn program_of(&self, rel: &str) -> Option<u64> {
        let fp = marks::program(rel);
        self.0.contains(&fp).then_some(fp)
    }

    pub(super) fn all(&self) -> impl Iterator<Item = u64> + '_ {
        self.0.iter().copied()
    }

    /// Those of `prints` that both computers held.
    pub(super) fn of<'a>(&'a self, prints: &'a HashSet<u64>) -> impl Iterator<Item = u64> + 'a {
        self.0.intersection(prints).copied()
    }

    /// Takes in what another record holds.
    pub(super) fn add(&mut self, other: Baseline) {
        self.0.extend(other.0);
    }

    /// How many files and links both held.
    pub(super) fn files(&self) -> usize {
        marks::files(self.0.iter().copied())
    }
}

impl Extend<u64> for Baseline {
    fn extend<I: IntoIterator<Item = u64>>(&mut self, it: I) {
        self.0.extend(it);
    }
}

impl FromIterator<u64> for Baseline {
    fn from_iter<I: IntoIterator<Item = u64>>(it: I) -> Self {
        Baseline(it.into_iter().collect())
    }
}

/// A file as one number, which both computers work out alike. Changing
/// how it is made only loses what older copies of the app kept: a sync
/// then infers no removals until the next transfer.
pub fn fingerprint(rel: &str, size: u64, mtime_ms: i64) -> u64 {
    let mut h = blake3::Hasher::new();
    // The length first, so no path runs into the numbers after it.
    h.update(&(rel.len() as u64).to_le_bytes());
    h.update(rel.as_bytes());
    h.update(&size.to_le_bytes());
    h.update(&mtime_ms.to_le_bytes());
    let mut first = [0u8; 8];
    first.copy_from_slice(&h.finalize().as_bytes()[..8]);
    u64::from_le_bytes(first)
}

/// A link as one number, from its path and where it points. Made under
/// a key of its own, so that it is never a file's: a version that keeps
/// no links looks up files only, and reads past these.
pub fn link_fingerprint(rel: &str, target: &str) -> u64 {
    let mut h = blake3::Hasher::new_derive_key("Project Transfer baseline: a link");
    h.update(&(rel.len() as u64).to_le_bytes());
    h.update(rel.as_bytes());
    h.update(target.as_bytes());
    let mut first = [0u8; 8];
    first.copy_from_slice(&h.finalize().as_bytes()[..8]);
    u64::from_le_bytes(first)
}

/// The fingerprint of `e`, if it is a file or a link.
pub(super) fn print_of(e: &Entry) -> Option<u64> {
    match &e.kind {
        Kind::File { size, mtime_ms, .. } => Some(fingerprint(&e.rel, *size, *mtime_ms)),
        Kind::Symlink { target } => Some(link_fingerprint(&e.rel, target)),
        Kind::Dir => None,
    }
}

fn program(e: &Entry) -> Option<u64> {
    let runs = matches!(e.kind, Kind::File { exec: true, .. });
    runs.then(|| marks::program(&e.rel))
}

/// All that a record holds of `e`.
pub(super) fn prints_of(e: &Entry) -> impl Iterator<Item = u64> + use<> {
    print_of(e).into_iter().chain(program(e))
}

/// The fingerprints of the files and links a transfer from `src` leaves
/// alike on both computers, unless writing one fails. Not among them:
/// what `usual` leaves out, which only "Send everything" moves and a sync
/// never counts, and the names the destination can't hold.
pub(super) fn expected(
    src: &Manifest,
    usual: Option<&Matcher>,
    skipped: &[(String, String)],
) -> Vec<u64> {
    let counted = counted(src, usual, skipped);
    counted.flat_map(prints_of).collect()
}

/// The same of the files in `near`, which are where the transfer goes by a
/// time that the disk there made of the one in `src` (`rounded`).
pub(super) fn expected_there(
    near: &Manifest,
    usual: Option<&Matcher>,
    skipped: &[(String, String)],
) -> Vec<u64> {
    let counted = counted(near, usual, skipped);
    let both = counted.flat_map(|e| prints_of(e).chain([twice(&e.rel)]));
    both.collect()
}

/// The same of the files that `m` lists by the time they were sent with
/// (`Manifest::own_times`): those that are `alike` on both computers.
pub(super) fn of_own_times(m: &Manifest, alike: impl Fn(&Entry) -> bool) -> Vec<u64> {
    let prints = |(rel, own): (&String, &i64)| {
        let i = m.entries.binary_search_by(|e| e.rel.cmp(rel)).ok()?;
        let Kind::File { size, .. } = m.entries[i].kind else {
            return None;
        };
        alike(&m.entries[i]).then(|| [fingerprint(rel, size, *own), twice(rel)])
    };
    m.own_times.iter().filter_map(prints).flatten().collect()
}

/// The files and links in `m` that a record is of.
fn counted<'a>(
    m: &'a Manifest,
    usual: Option<&'a Matcher>,
    skipped: &'a [(String, String)],
) -> impl Iterator<Item = &'a Entry> {
    let skipped: HashSet<&str> = skipped.iter().map(|(rel, _)| rel.as_str()).collect();
    let mut seen = HashMap::new();
    let mut usual_keeps =
        move |rel: &str| usual.is_none_or(|u| !u.leaves_out_with(rel, false, &mut seen));
    let mut arrives = move |rel: &str| !skipped.contains(rel) && usual_keeps(rel);
    let all = m.entries.iter();
    all.filter(move |e| e.kind != Kind::Dir && arrives(&e.rel))
}

/// What a transfer leaves of a folder on both computers.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Settled {
    pub(super) held: Vec<u64>,
    /// See `Baselines::underway`, for the computer that the transfer goes to.
    pub(super) underway: Vec<u64>,
}

/// What `c` puts in place where the transfer goes.
fn new(c: &Change) -> Option<&Entry> {
    match c {
        Change::Add(e)
        | Change::Update { entry: e, .. }
        | Change::Replace { entry: e }
        | Change::TimestampOnly(e) => Some(e),
        Change::RemoveFile(_) | Change::RemoveDir { .. } => None,
    }
}

/// `f.baseline` as the transfer leaves it. The files and links of a change
/// that was unticked or `failed` may now differ between the two computers:
/// each loses its new fingerprint and keeps what both held before, if
/// anything, so the next transfer still sees which side changed it.
pub(super) fn settled(f: &FolderPreview, failed: &HashSet<&str>) -> Vec<u64> {
    if failed.is_empty() && f.unticked.is_empty() {
        return f.baseline.to_vec();
    }
    let left = |rel: &str| f.is_unticked(rel) || under_any(rel, |p| failed.contains(p));
    let gone: HashSet<u64> = f
        .plan
        .changes
        .iter()
        .filter_map(new)
        .filter(|e| left(&e.rel))
        .flat_map(prints_of)
        .collect();
    let kept = f.before.iter().filter(|(rel, _)| left(rel));
    f.baseline
        .iter()
        .copied()
        .filter(|fp| !gone.contains(fp))
        .chain(kept.map(|(_, fp)| *fp))
        .collect()
}

/// Puts in `held`, which `settled` made of `f`, what was `sent` in place of
/// what the preview had: a file can change in between, such as a log, and by
/// the old fingerprint its next change would read as one of both computers.
pub(super) fn as_sent(
    held: &mut Vec<u64>,
    f: &FolderPreview,
    failed: &HashSet<&str>,
    sent: &HashMap<String, u64>,
) {
    let entry = |c: &Change| match c {
        Change::Add(e) | Change::Update { entry: e, .. } | Change::Replace { entry: e } => {
            Some((print_of(e)?, sent.get(&e.rel).copied()?))
                .filter(|(was, now)| was != now && !failed.contains(&*e.rel))
        }
        _ => None,
    };
    let other: HashMap<u64, u64> = f.chosen().filter_map(entry).collect();
    if !other.is_empty() {
        for print in held {
            *print = other.get(print).copied().unwrap_or(*print);
        }
    }
}

/// Adds to `held`, which `settled` made of `f`, the files that arrived and
/// that the disk there has by a time of its `own`, each by its fingerprint
/// with that one. By the time it was sent with alone, a change of the other
/// copy would later read as one of both computers.
pub(super) fn by_own_time(
    held: &mut Vec<u64>,
    f: &FolderPreview,
    failed: &HashSet<&str>,
    own: &HashMap<String, u64>,
) {
    if own.is_empty() {
        return;
    }
    let on_record: HashSet<u64> = f.baseline.iter().copied().collect();
    let went = f.chosen().filter_map(new).filter(|e| {
        let failed = under_any(&e.rel, |p| failed.contains(p));
        !failed && print_of(e).is_some_and(|print| on_record.contains(&print))
    });
    held.extend(went.flat_map(|e| {
        let print = own.get(&e.rel).copied();
        print.into_iter().flat_map(|print| [print, twice(&e.rel)])
    }));
}

/// Takes out of `held` what nobody knows of: of the lines in `unsure`, which
/// were on their way as the transfer broke off or took a part of a folder
/// along, both what both held before and what was `sent`.
pub(super) fn underway(
    held: &mut Vec<u64>,
    f: &FolderPreview,
    unsure: &HashSet<&str>,
    sent: &HashMap<String, u64>,
) -> Vec<u64> {
    if unsure.is_empty() {
        return Vec::new();
    }
    let under = |rel: &str| under_any(rel, |p| unsure.contains(p));
    let before = f.before.iter().filter(|(rel, _)| under(rel));
    let new = f.chosen().filter(|c| unsure.contains(c.rel()));
    let new = new.filter_map(self::new).flat_map(|e| {
        let print = sent.get(&e.rel).copied().or_else(|| print_of(e));
        print.into_iter().chain(program(e))
    });
    let all: HashSet<u64> = before.map(|(_, print)| *print).chain(new).collect();
    held.retain(|print| !all.contains(print));
    all.into_iter().collect()
}

#[cfg(test)]
#[path = "baseline_tests.rs"]
mod tests;
