//! Changes that would overwrite or remove what the receiving computer
//! changed since the two computers' last transfer, which the preview
//! leaves unticked, and what both held of each file a change touches,
//! which a file left as it was keeps in the next baseline.

use super::baseline::{Baseline, twice};
use crate::ignore_rules::Matcher;
use crate::manifest::{Change, Entry, Kind, Manifest, Plan};
use crate::model::Os;
use over::Names;
use std::collections::{BTreeMap, BTreeSet, HashMap};

mod apart;
mod over;

pub(super) use apart::apart;

/// What the comparison read, as `find` needs it.
pub(super) struct Read<'a> {
    /// The receiving computer's copy of the folder.
    pub(super) dst: &'a Manifest,
    /// What both held when their last transfer ended, if either kept it.
    pub(super) both: Option<&'a Baseline>,
    /// What either still has on record of an earlier transfer between the
    /// two, as where one of them moved the project with another computer
    /// since. It doesn't say which side changed a file since, so no tick
    /// goes by it. It does show that the sending computer had a file that is
    /// still as it was then, which is all `unproven` asks.
    pub(super) own: Option<&'a Baseline>,
    /// With "Send everything", the usual ignore list: what it leaves out
    /// never moved between them, so nothing records it.
    pub(super) usual: Option<&'a Matcher>,
    /// The receiving computer's system, by which writing `Plan.txt` writes
    /// over `plan.txt` or not.
    pub(super) dest_os: Os,
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Found {
    /// See `FolderPreview::newer`.
    pub(super) newer: BTreeSet<String>,
    /// See `FolderPreview::before`.
    pub(super) before: Vec<(String, u64)>,
    /// See `FolderPreview::unproven`.
    pub(super) unproven: BTreeSet<String>,
    /// See `FolderPreview::over`.
    pub(super) over: BTreeMap<String, String>,
    /// See `FolderPreview::brings_back`.
    pub(super) brings_back: BTreeSet<String>,
    /// See `FolderPreview::own_bit`.
    pub(super) own_bit: BTreeSet<String>,
}

/// What the record of the last transfer says of one copy of a file or
/// link.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Was {
    /// Nothing says: there is no record, it is a folder, the record
    /// leaves its path out, or it is a link the record doesn't hold.
    Unknown,
    /// Both held it as it is now: its fingerprint.
    Held(u64),
    /// A file changed or added since.
    Changed,
}

impl Was {
    fn held(self) -> Option<u64> {
        match self {
            Was::Held(print) => Some(print),
            Was::Unknown | Was::Changed => None,
        }
    }
}

/// A change counts as newer on the receiving computer when its copy there
/// changed since the last transfer while the sending computer's didn't,
/// or when both did, or nothing records either, and the receiving copy's
/// time is later. Only that time is known without a record, so a removal
/// then never counts. Fixing a time loses nothing, and neither does adding
/// a file, unless its name is another spelling of one that the disk there
/// has: then the same goes for it as for a change of that one. A
/// repository's own files under `.git`, which change with every commit and
/// only make sense together, don't count.
///
/// A change is unproven when it writes over or removes a file or link on
/// the receiving computer that no record shows as both held it: that one
/// may be work nobody else has, whatever the times say and under `.git`
/// too. A folder is only what is in it, and what the ignore list leaves
/// out is in it too, which no record ever holds. Adding another spelling
/// of a name does that too: a file or link is written over, and a folder
/// goes with all that is in it unless what is added is a folder, which only
/// renames it.
///
/// A file that the receiving computer made a program, or no program any more,
/// is newer there where the two differ in nothing else. Such a hook in a
/// repository is too.
pub(super) fn find(plan: &Plan, read: &Read) -> Found {
    let mut seen = HashMap::new();
    let mut found = Found::default();
    let names = Names::of(plan, read);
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
        let mine_was = mine.map_or(Was::Unknown, |e| was(read, e, &mut seen));
        let theirs_was: Vec<Was> = theirs.iter().map(|&e| was(read, e, &mut seen)).collect();
        let loses = !matches!(c, Change::Add(_) | Change::TimestampOnly(_));
        let mut taken = theirs.iter().zip(&theirs_was);
        let mut unproven = loses
            && (taken.any(|(e, w)| lost(read, e, *w, &mut seen)) || holds_ignored(read.dst, rel));
        let mut newer = match c {
            Change::Add(_) | Change::TimestampOnly(_) => false,
            Change::Update { dest_newer, .. } => {
                let theirs = theirs_was.first().copied().unwrap_or(Was::Unknown);
                later(mine_was, theirs, *dest_newer)
            }
            Change::Replace { .. } | Change::RemoveFile(_) | Change::RemoveDir { .. } => {
                theirs_was.contains(&Was::Changed)
            }
        };
        let touched = mine.into_iter().zip([mine_was]);
        let of_theirs = theirs.iter().copied().zip(theirs_was.iter().copied());
        for (e, w) in touched.chain(of_theirs) {
            let program = read.both.and_then(|b| b.program_of(&e.rel));
            let held = w.held().into_iter().chain(program);
            found.before.extend(held.map(|fp| (e.rel.clone(), fp)));
        }
        // Neither copy changed. By two times where one of the disks can't
        // hold the other's (`rounded`).
        let theirs_held = theirs_was.first().and_then(|w| w.held());
        let as_held = mine_was.held().zip(theirs_held);
        if as_held.is_some_and(|(mine, theirs)| mine != theirs) {
            found.before.push((rel.to_string(), twice(rel)));
        }
        let in_repository = rel.split('/').any(|part| part == ".git");
        let mut bit_alone = false;
        if let (Change::Update { entry, .. }, Some(theirs)) = (c, theirs.first())
            && changed_its_bit(read, entry, theirs)
        {
            found.own_bit.insert(rel.to_string());
            bit_alone = as_held.is_some() || stamp(entry) == stamp(theirs);
        }
        let over = match c {
            Change::Add(e) => names.under(e, read, &mut seen),
            _ => None,
        };
        if let Change::Add(e) = c
            && over.is_none()
            && e.kind != Kind::Dir
            && !lost(read, e, mine_was, &mut seen)
        {
            found.brings_back.insert(rel.to_string());
        }
        if let Some(over) = over {
            (newer, unproven) = (over.newer, over.unproven);
            // By this line, which says whether they stay: none has the name
            // as it is spelled there.
            let rest = over
                .before
                .iter()
                .filter(|fp| mine_was.held() != Some(**fp));
            found.before.extend(rest.map(|fp| (rel.to_string(), *fp)));
            let old = over.old.filter(|_| !in_repository);
            found.over.extend(old.map(|old| (rel.to_string(), old)));
        }
        if unproven {
            found.unproven.insert(rel.to_string());
        }
        if newer && !in_repository || bit_alone {
            found.newer.insert(rel.to_string());
        }
    }
    found
}

/// Whether `theirs` was made a program on the receiving computer, or no
/// program any more, since both held it: `mine` is as it was then.
fn changed_its_bit(read: &Read, mine: &Entry, theirs: &Entry) -> bool {
    let runs = |e: &Entry| matches!(e.kind, Kind::File { exec: true, .. });
    let ran = |b: &Baseline| b.program_of(&theirs.rel).is_some();
    runs(mine) != runs(theirs) && read.both.is_some_and(|b| ran(b) != runs(theirs))
}

fn stamp(e: &Entry) -> Option<(u64, i64)> {
    match e.kind {
        Kind::File { size, mtime_ms, .. } => Some((size, mtime_ms)),
        _ => None,
    }
}

/// Whether the receiving computer's copy of a file is the newer one, by what
/// the record says of the two and, where that doesn't tell, by their times.
fn later(mine: Was, theirs: Was, dest_newer: bool) -> bool {
    match (mine, theirs) {
        (_, Was::Held(_)) => false,
        (Was::Held(_), Was::Changed) => true,
        _ => dest_newer,
    }
}

/// What the record both computers share says of `e`.
fn was(read: &Read, e: &Entry, seen: &mut HashMap<String, bool>) -> Was {
    read.both.map_or(Was::Unknown, |b| said(b, read, e, seen))
}

/// What `record` says of `e`. A link is held or unknown, never changed:
/// a record written before links were kept holds none, and must not make
/// every link look changed.
fn said(record: &Baseline, read: &Read, e: &Entry, seen: &mut HashMap<String, bool>) -> Was {
    let outside = |seen: &mut HashMap<String, bool>| {
        let usual = read.usual;
        usual.is_some_and(|u| u.leaves_out_with(&e.rel, false, seen))
    };
    match &e.kind {
        Kind::Dir => Was::Unknown,
        _ if outside(seen) => Was::Unknown,
        Kind::File { size, mtime_ms, .. } => record
            .fingerprint_of(&e.rel, *size, *mtime_ms)
            .map_or(Was::Changed, Was::Held),
        Kind::Symlink { target } => record
            .link_fingerprint_of(&e.rel, target)
            .map_or(Was::Unknown, Was::Held),
    }
}

/// Whether replacing or removing `e`, of which the shared record says
/// `was`, takes what no record shows the other computer ever had.
fn lost(read: &Read, e: &Entry, was: Was, seen: &mut HashMap<String, bool>) -> bool {
    if e.kind == Kind::Dir || matches!(was, Was::Held(_)) {
        return false;
    }
    let own = read.own.map_or(Was::Unknown, |o| said(o, read, e, seen));
    !matches!(own, Was::Held(_))
}

/// Whether the receiving computer's folder at `rel` holds files that its
/// ignore list leaves out, at any depth. They go with the folder, and no
/// record ever holds them. What the system or this app dropped there by
/// itself is not among them: nobody made it, and Finder alone leaves a
/// file in most folders it has shown.
fn holds_ignored(dst: &Manifest, rel: &str) -> bool {
    let count = |of: &std::collections::BTreeMap<String, u64>| of.get(rel).copied().unwrap_or(0);
    count(&dst.ignored_in_dir) > count(&dst.clutter_in_dir)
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

#[cfg(test)]
#[path = "newer_unproven_tests.rs"]
mod unproven_tests;

#[cfg(test)]
#[path = "newer_link_tests.rs"]
mod link_tests;

#[cfg(test)]
#[path = "newer_back_tests.rs"]
mod back_tests;
