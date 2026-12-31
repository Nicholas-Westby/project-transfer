//! A check for changes: one project's copies on both computers counted as
//! Sync counts them before it picks a way, with no preview built. The core
//! checks the starred projects every few minutes (`core::watch`), so what
//! earlier checks learned by hashing is kept (`Known`).

use super::changed::Paths;
use super::listed::Listing;
use super::look::{For, Looked, look};
use super::preview::TransferRequest;
use super::scans::Hashes;
use crate::manifest::{Kind, Manifest};
use crate::model::{Description, Direction, FolderId, ProjectId};
use crate::net::{Connection, Shared};
use crate::protocol::ProjectSummary;
use std::collections::{HashMap, HashSet};

/// What a check found.
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    /// Neither computer has newer files or a newer description.
    Same,
    Newer(Newer),
    /// The other computer doesn't have the project yet. `files` is how many
    /// a push would send it.
    NotThere {
        files: u64,
    },
}

/// What is newer on each computer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Newer {
    /// Files changed, added or removed here since the two computers' last
    /// transfer, as Sync counts them.
    pub here: u64,
    /// The same, on the other computer.
    pub there: u64,
    /// Where the description was edited later, when the two differ.
    pub description: Option<Side>,
}

impl Newer {
    /// What a check found, where these are all that differs besides the files
    /// in `list` that both changed.
    fn found(self, list: &Listing) -> Found {
        // Two edits of the same time have no later side, and differ all the
        // same.
        match self == Newer::default() && list.both.is_empty() {
            true => Found::Same,
            false => Found::Newer(self),
        }
    }
}

impl Found {
    /// The same for a computer that takes files alone from this one: an edit
    /// of the description here is nothing to push then.
    pub(crate) fn of_files_alone(self, list: &Listing) -> Found {
        match self {
            Found::Newer(n) if n.description == Some(Side::Here) => {
                let description = None;
                Newer { description, ..n }.found(list)
            }
            found => found,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    There,
}

/// Counts what is newer on each side of `project`, as Sync would before
/// choosing a way. `theirs` is the other computer's list of projects.
pub async fn check(
    conn: &mut Connection,
    shared: &Shared,
    project: ProjectId,
    theirs: &[ProjectSummary],
    known: &mut Known,
) -> anyhow::Result<Found> {
    let checked = check_listed(conn, shared, project, theirs, known).await?;
    Ok(checked.0)
}

/// `check`, and which files it counted.
pub async fn check_listed(
    conn: &mut Connection,
    shared: &Shared,
    project: ProjectId,
    theirs: &[ProjectSummary],
    known: &mut Known,
) -> anyhow::Result<(Found, Listing)> {
    let req = TransferRequest {
        peer: conn.peer_id(),
        project,
        // A look counts both ways; nothing reads this.
        direction: Direction::Push,
        send_everything: false,
        only_chosen: false,
    };
    let list = Paths {
        listing: Some(Listing::default()),
        ..Default::default()
    };
    let what = For {
        known: Some(known),
        list: Some(list),
        pass: None,
    };
    let looked = look(conn, shared, &req, theirs, what).await?;
    Ok(counted(looked))
}

/// What a look that lists files found.
pub(super) fn counted(looked: Looked) -> (Found, Listing) {
    let mut listing = looked.paths.and_then(|p| p.listing).unwrap_or_default();
    let twice = listing.finish();
    listing.recorded = looked.compared > 0;
    let t = looked.tally;
    let Some(info) = looked.info else {
        return (Found::NotThere { files: t.here }, listing);
    };
    let mine = looked.local.map(|p| p.description).unwrap_or_default();
    let description = edited_later(&mine, &info.description);
    let newer = Newer {
        here: t.here,
        there: t.there.saturating_sub(twice),
        description,
    };
    (newer.found(&listing), listing)
}

/// Where the description was edited later, when the two copies differ.
pub(super) fn edited_later(mine: &Description, theirs: &Description) -> Option<Side> {
    if mine.replaces(theirs) {
        Some(Side::Here)
    } else if theirs.replaces(mine) {
        Some(Side::There)
    } else {
        None
    }
}

/// What hashing found in earlier checks: whether a file whose two copies
/// differ only in time holds the same content on both. That stands while
/// neither copy changes size or time, so such a file is hashed once rather
/// than at every check, which matters after a tool touched many files.
#[derive(Debug, Default)]
pub struct Known {
    folders: HashMap<FolderId, HashMap<String, Learned>>,
}

/// One file's two copies as they were when hashed, as (size, time) each,
/// and whether their content matched.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Learned {
    here: (u64, i64),
    there: (u64, i64),
    same: bool,
}

impl Known {
    /// Of `needs`, the paths in `folder` whose copies are known to hold the
    /// same content, and those still to hash.
    pub(super) fn recall(
        &self,
        folder: FolderId,
        needs: &[String],
        here: &Manifest,
        there: &Manifest,
    ) -> (HashSet<String>, Vec<String>) {
        let learned = self.folders.get(&folder);
        let mut same = HashSet::new();
        let mut ask = Vec::new();
        for rel in needs {
            let now = stamps(rel, here, there);
            let still = learned
                .and_then(|l| l.get(rel))
                .filter(|l| now == Some((l.here, l.there)));
            match still {
                Some(l) if l.same => {
                    same.insert(rel.clone());
                }
                Some(_) => {}
                None => ask.push(rel.clone()),
            }
        }
        (same, ask)
    }

    /// Keeps, for each of `needs` in `folder`, what `hashes` found or what
    /// was known already, and forgets the folder's other paths, whose
    /// copies no longer differ only in time.
    pub(super) fn keep(
        &mut self,
        folder: FolderId,
        needs: &[String],
        (mine, theirs): &Hashes,
        here: &Manifest,
        there: &Manifest,
    ) {
        let old = self.folders.remove(&folder).unwrap_or_default();
        let mut now = HashMap::new();
        for rel in needs {
            let Some((h, t)) = stamps(rel, here, there) else {
                continue;
            };
            let learned = match (mine.get(rel), theirs.get(rel)) {
                (Some(a), Some(b)) => Learned {
                    here: h,
                    there: t,
                    same: a == b,
                },
                // Not hashed this time, or a copy couldn't be read: only
                // what was known about these very copies still holds.
                _ => match old.get(rel) {
                    Some(l) if (l.here, l.there) == (h, t) => *l,
                    _ => continue,
                },
            };
            now.insert(rel.clone(), learned);
        }
        if !now.is_empty() {
            self.folders.insert(folder, now);
        }
    }
}

/// `rel`'s (size, time) on each side, when it is a file on both.
fn stamps(rel: &str, here: &Manifest, there: &Manifest) -> Option<((u64, i64), (u64, i64))> {
    Some((stamp(rel, here)?, stamp(rel, there)?))
}

pub(super) fn stamp(rel: &str, m: &Manifest) -> Option<(u64, i64)> {
    // Entries are sorted by path; a miss only means hashing again.
    let at = m
        .entries
        .binary_search_by(|e| e.rel.as_str().cmp(rel))
        .ok()?;
    match m.entries[at].kind {
        Kind::File { size, mtime_ms, .. } => Some((size, mtime_ms)),
        _ => None,
    }
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
