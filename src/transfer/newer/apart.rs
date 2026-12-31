//! The removal of a folder for a pass of a continuous push or pull, which
//! nobody looks over. As one line it would take what the receiving computer
//! has of its own in there, or leave all of it for that, and what both had
//! would then read as changed.

use super::{Read, holds_ignored, lost, was, within};
use crate::manifest::{Change, Entry, Kind, Plan};
use crate::transfer::chosen::repository;
use crate::transfer::replaced::above;
use std::collections::{HashMap, HashSet};

/// Has a folder's line stand for it only where all that is in it was held by
/// both, and gives each file a line of its own where not. What stays has
/// none. One with no files in it goes where both `had` it: its user may just
/// have made it, to put something there.
pub(in crate::transfer) fn apart(plan: &mut Plan, read: &Read, had: impl Fn(&str) -> bool) {
    let mut seen = HashMap::new();
    for c in std::mem::take(&mut plan.changes) {
        let Change::RemoveDir { rel, .. } = &c else {
            plan.changes.push(c);
            continue;
        };
        let all: Vec<&Entry> = within(read.dst, rel).collect();
        let stays = stays(&all, read, &mut seen);
        let mut whole = HashSet::new();
        for e in all {
            // A repository only makes sense whole.
            let kept =
                stays.contains(&*e.rel) || repository(&e.rel).is_some_and(|r| stays.contains(r));
            if kept || above(&e.rel).any(|a| whole.contains(a)) {
                continue;
            }
            if e.kind != Kind::Dir {
                plan.changes.push(Change::RemoveFile(e.rel.clone()));
                continue;
            }
            let inside = within(read.dst, &e.rel);
            let files = inside.filter(|e| e.kind != Kind::Dir).count() as u64;
            if files > 0 || had(&e.rel) {
                whole.insert(&*e.rel);
                plan.changes.push(Change::RemoveDir {
                    rel: e.rel.clone(),
                    files,
                    ignored: read.dst.ignored_in_dir.get(&e.rel).copied().unwrap_or(0),
                });
            }
        }
    }
}

/// What the receiving computer has of its own among `all`, and the folders
/// around that.
fn stays<'a>(all: &[&'a Entry], read: &Read, seen: &mut HashMap<String, bool>) -> HashSet<&'a str> {
    let mut stays = HashSet::new();
    for e in all {
        let own = match e.kind {
            Kind::Dir => holds_ignored(read.dst, &e.rel),
            _ => {
                let was = was(read, e, seen);
                lost(read, e, was, seen)
            }
        };
        if own {
            stays.extend(std::iter::once(&*e.rel).chain(above(&e.rel)));
        }
    }
    stays
}

#[cfg(test)]
#[path = "apart_tests.rs"]
mod tests;
