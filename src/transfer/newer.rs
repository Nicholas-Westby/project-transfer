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
    /// The receiving computer's own record of its last transfer with the
    /// other one, where `both` is missing only because the other computer
    /// moved the project with another since. It doesn't say which side
    /// changed a file since, so no tick goes by it. It does show that the
    /// other computer had a file that is still as it was then, which is
    /// all `unproven` asks.
    pub(super) own: Option<&'a Baseline>,
    /// With "Send everything", the usual ignore list: what it leaves out
    /// never moved between them, so nothing records it.
    pub(super) usual: Option<&'a Matcher>,
    /// Whether the receiving computer's disk holds one name per spelling
    /// in any case, so that writing `Plan.txt` writes over `plan.txt`.
    pub(super) one_name_per_case: bool,
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Found {
    /// See `FolderPreview::newer`.
    pub(super) newer: BTreeSet<String>,
    /// See `FolderPreview::before`.
    pub(super) before: Vec<(String, u64)>,
    /// See `FolderPreview::unproven`.
    pub(super) unproven: BTreeSet<String>,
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

/// A change counts as newer on the receiving computer when its copy there
/// changed since the last transfer while the sending computer's didn't,
/// or when both did, or nothing records either, and the receiving copy's
/// time is later. Only that time is known without a record, so a removal
/// then never counts. Adding a file, or fixing a time, loses nothing.
/// Neither do a repository's own files under `.git`, which change with
/// every commit and only make sense together.
///
/// A change is unproven when it writes over or removes a file or link on
/// the receiving computer that no record shows as both held it: that one
/// may be work nobody else has, whatever the times say and under `.git`
/// too. A folder is only what is in it, and what the ignore list leaves
/// out is in it too, which no record ever holds. Adding a name does that
/// too where the disk has one of that name in other case: a file or link
/// is written over, and a folder goes with all that is in it unless what
/// is added is a folder, which only renames it.
pub(super) fn find(plan: &Plan, read: &Read) -> Found {
    let mut seen = HashMap::new();
    let mut found = Found::default();
    let adds = |c: &Change| matches!(c, Change::Add(_));
    let mut spelled: HashMap<String, Vec<&Entry>> = HashMap::new();
    if read.one_name_per_case && plan.changes.iter().any(adds) {
        for e in &read.dst.entries {
            spelled.entry(e.rel.to_lowercase()).or_default().push(e);
        }
    }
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
        // An added name is not on the receiving computer as spelled, so
        // any it has in this case-blind sense is the one written over.
        let same = spelled.get(&rel.to_lowercase()).filter(|_| adds(c));
        let adds_folder = mine.is_some_and(|e| e.kind == Kind::Dir);
        for &e in same.into_iter().flatten() {
            let goes: Vec<&Entry> = match e.kind {
                // Renamed, with all that is in it.
                Kind::Dir if adds_folder => continue,
                Kind::Dir => within(read.dst, &e.rel).collect(),
                _ => vec![e],
            };
            // By the line that writes over them, which says whether they
            // stay: no line has the name as it is spelled there.
            for &g in &goes {
                if let Was::Held(fp) = was(read, g, &mut seen) {
                    found.before.push((rel.to_string(), fp));
                }
            }
            let mut takes = |g: &&Entry| {
                let was = was(read, g, &mut seen);
                lost(read, g, was, &mut seen)
            };
            unproven = unproven || goes.iter().any(&mut takes) || holds_ignored(read.dst, &e.rel);
        }
        if unproven {
            found.unproven.insert(rel.to_string());
        }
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
