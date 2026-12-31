//! Which lines of a preview start ticked for what its user had in front of
//! them (`Seen`): what they ticked there, as far as it is still true, and
//! nothing that the other computer did in the meantime.

use super::super::baseline::{is_program, print_of};
use super::super::changed::Edit;
use super::super::chosen::{line_of, repository};
use super::super::preview::{FolderPreview, Preview, under_any};
use super::Seen;
use crate::manifest::{Change, Entry, Kind};
use crate::plain::fold;
use std::collections::{BTreeSet, HashMap, HashSet};

impl Seen {
    /// Leaves ticked in `p` what this asks for. A transfer of all of the
    /// project, which was one as the other computer had changed nothing,
    /// also takes what else its own computer did by now.
    pub fn tick(&self, p: &mut Preview) {
        let whole = !p.request.only_chosen;
        for f in &mut p.folders {
            (f.unticked, f.held) = lines(self, f, whole);
        }
        if self.description {
            p.choose_description();
        }
    }
}

/// The lines of `f` that start unticked, and which of the files among them
/// stay as the other computer changed them: those that were ticked, or any,
/// where the `whole` project goes.
fn lines(seen: &Seen, f: &FolderPreview, whole: bool) -> (BTreeSet<String>, BTreeSet<String>) {
    let (asked, before, stays) = (seen.of(f.folder), Before::of(f), Stays::of(seen, f));
    let listed = |rel: &str| under_any(rel, |p| asked.contains_key(p));
    let changes = &f.plan.changes;
    let others = changes.iter().filter(|c| theirs(f, &before, c, whole));
    let others: HashSet<&str> = others.map(|c| one(c.rel())).collect();
    // What the list had no room for, a repository for all that is in it.
    let own = changes.iter().filter(|c| seen.cut && !is_folder(c));
    let own = own.filter(|c| !matches!(c, Change::TimestampOnly(_)));
    let own: HashSet<&str> = own.map(|c| one(c.rel())).collect();

    let (mut goes, mut held, mut barred) = (HashSet::new(), BTreeSet::new(), HashSet::new());
    // What takes another thing's place comes first: nothing goes into a
    // folder that doesn't go.
    let takes = |c: &&Change| matches!(c, Change::Replace { .. });
    let rest = changes.iter().filter(|c| !takes(c) && !is_folder(c));
    for c in changes.iter().filter(takes).chain(rest) {
        let rel = c.rel();
        let listed = listed(rel) || before.goes(c, &asked);
        let theirs = f.newer.contains(rel) || others.contains(one(rel));
        if theirs && !seen.over && (listed || whole) {
            held.insert(rel.to_owned());
        }
        let wanted = listed || whole || own.contains(one(rel));
        let free = !theirs || (seen.over && listed);
        let open = !over(rel).any(|p| barred.contains(p));
        if wanted && free && open && !stays.takes(rel) {
            goes.insert(rel);
        } else if takes(&c) {
            barred.insert(rel);
        }
    }
    // A folder goes by what is in it, and an empty one of a repository by
    // that.
    let opened: HashSet<&str> = goes.iter().flat_map(|r| over(r)).collect();
    let files = changes.iter().filter(|c| !is_folder(c)).map(Change::rel);
    let filled: HashSet<&str> = files.flat_map(over).collect();
    let folder = |rel: &str| {
        let bare = !filled.contains(rel) && !others.contains(one(rel)) && !stays.takes(rel);
        let within = one(rel) != rel && own.contains(one(rel));
        opened.contains(rel) || bare && (whole || within || listed(rel))
    };
    let out = changes.iter().filter(|c| match c.rel() {
        rel if is_folder(c) => !folder(rel),
        rel => !goes.contains(rel),
    });
    let unticked = out.map(|c| line_of(c.rel()).to_owned());
    (unticked.collect(), held)
}

/// Whether the other computer had a hand in what `c` writes over, brings
/// back or removes since the last transfer.
fn theirs(f: &FolderPreview, before: &Before, c: &Change, whole: bool) -> bool {
    match c {
        Change::TimestampOnly(_) => false,
        // Both had it as it is, so that one removed it.
        Change::Add(e) if before.has(e) => true,
        Change::Add(_) | Change::Update { .. } => f.unproven.contains(c.rel()),
        // Files that are ignored there, or a link that nothing records,
        // don't say who changed what: with all of the project they go too.
        _ if whole && repository(c.rel()).is_none() => f.newer.contains(c.rel()),
        _ => f.unproven.contains(c.rel()),
    }
}

/// What was left out on purpose, and what would take that along.
struct Stays<'a> {
    /// The paths, and the folders over those that the other computer has.
    paths: HashSet<&'a str>,
    /// The names there that no line is about, as they are held for others
    /// that a line has: ones in another case or spelled another way.
    silent: HashSet<String>,
}

impl<'a> Stays<'a> {
    fn of(seen: &'a Seen, f: &FolderPreview) -> Stays<'a> {
        let known: HashSet<&str> = f.plan.changes.iter().map(Change::rel).collect();
        let mut all = Stays {
            paths: HashSet::new(),
            silent: HashSet::new(),
        };
        for l in seen.left.iter().filter(|l| l.folder == f.folder) {
            all.paths.insert(&l.rel);
            if l.edit != Edit::Added {
                all.paths.extend(over(&l.rel));
                all.silent
                    .extend((!known.contains(&l.rel[..])).then(|| fold(&l.rel)));
            }
        }
        all
    }

    /// Whether the change at `rel` is one of them or would take one along.
    fn takes(&self, rel: &str) -> bool {
        self.paths.contains(one(rel)) || !self.silent.is_empty() && self.silent.contains(&fold(rel))
    }
}

/// A repository for all that is in it.
fn one(rel: &str) -> &str {
    repository(rel).unwrap_or(rel)
}

/// The folders `rel` is in.
fn over(rel: &str) -> impl Iterator<Item = &str> {
    rel.match_indices('/').map(|(i, _)| &rel[..i])
}

fn is_folder(c: &Change) -> bool {
    matches!(c, Change::Add(e) if e.kind == Kind::Dir)
}

/// What both computers held after their last transfer of the files that a
/// folder's changes touch, by path.
pub(super) struct Before<'a>(Vec<(&'a str, u64)>);

impl<'a> Before<'a> {
    pub(super) fn of(f: &'a FolderPreview) -> Before<'a> {
        let all = f.before.iter().map(|(rel, print)| (&rel[..], *print));
        let mut all: Vec<_> = all.filter(|(_, print)| !is_program(*print)).collect();
        all.sort_unstable();
        Before(all)
    }

    /// Whether both had `e` as it is now. A file that only got its name in
    /// another case is here by its new name, with the old one's fingerprint.
    fn has(&self, e: &Entry) -> bool {
        print_of(e).is_some_and(|print| self.0.binary_search(&(&e.rel, print)).is_ok())
    }

    /// The files that `c` takes along with a folder, by name. None if there
    /// is one among them that both didn't hold as it is.
    pub(super) fn taken(&self, c: &Change) -> Option<impl Iterator<Item = &'a str>> {
        let Change::RemoveDir { rel, files, .. } = c else {
            return None;
        };
        let inside = format!("{rel}/");
        let all = &self.0[self.0.partition_point(|(r, _)| *r < &inside[..])..];
        let all = &all[..all.partition_point(|(r, _)| r.starts_with(&inside))];
        (all.len() as u64 == *files).then(|| all.iter().map(|(r, _)| *r))
    }

    /// Whether `c` removes a folder with files in it, all of which were to
    /// go.
    fn goes(&self, c: &Change, asked: &HashMap<&str, Edit>) -> bool {
        let plain = matches!(
            c,
            Change::RemoveDir {
                files: 1..,
                ignored: 0,
                ..
            }
        );
        let gone = |r| under_any(r, |p| asked.get(p) == Some(&Edit::Removed));
        plain && self.taken(c).is_some_and(|mut all| all.all(gone))
    }
}

#[cfg(test)]
#[path = "ticks_tests.rs"]
mod tests;
