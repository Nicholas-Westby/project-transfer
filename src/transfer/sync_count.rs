//! How a sync picks its direction: count the files each side changed,
//! added or removed since the two computers' last transfer, and go from
//! the side with more.

use super::baseline::Baseline;
use super::changed::{Edit, Paths};
use super::check::Side;
use super::clashes::beside;
use super::replaced::above;
use super::unholdable::windows_holds;
use crate::manifest::{Kind, Manifest};
use crate::model::Os;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

pub use super::sync_choice::SyncChoice;

/// Files with newer changes on each side, and when each side's newest
/// change was made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub here: u64,
    pub there: u64,
    /// The modified time of the newest change counted for each side. A
    /// removal counts without one: when it happened is not known.
    pub newest_here: Option<i64>,
    pub newest_there: Option<i64>,
    /// Of those, files counted because that side removed them since the
    /// last transfer.
    pub removed_here: u64,
    pub removed_there: u64,
    /// Files one side lacks that counted as new because nothing kept what
    /// both held after the last transfer; some may have been removed.
    pub unrecorded: u64,
}

impl Tally {
    fn here_changed(&mut self, at: Option<i64>) {
        self.here += 1;
        self.newest_here = self.newest_here.max(at);
    }

    fn there_changed(&mut self, at: Option<i64>) {
        self.there += 1;
        self.newest_there = self.newest_there.max(at);
    }
}

/// Each file's size, modified time and executable bit, by path.
type Files<'a> = HashMap<&'a str, (u64, i64, bool)>;

/// Each file of `m` by path, as (the project's files, the repository's
/// own files under a `.git` folder). Folders and links are not counted, nor
/// with `windows` the names Windows can't hold.
fn files(m: &Manifest, windows: bool) -> (Files<'_>, Files<'_>) {
    m.entries
        .iter()
        .filter(|e| !windows || windows_holds(&e.rel))
        .filter_map(|e| match e.kind {
            Kind::File {
                size,
                mtime_ms,
                exec,
            } => Some((e.rel.as_str(), (size, mtime_ms, exec))),
            _ => None,
        })
        .partition(|(rel, _)| !rel.split('/').any(|part| part == ".git"))
}

/// Adds one folder's files to `t`. `here` and `there` are the folder on
/// each computer, None where it is missing; `same` holds the paths whose
/// content matches although their times differ; `both` is what both held
/// when their last transfer ended, if the project last moved between them
/// and one of them kept it; `os` is the system here and the one there.
pub fn tally_folder(
    t: &mut Tally,
    here: Option<&Manifest>,
    there: Option<&Manifest>,
    same: &HashSet<String>,
    both: Option<&Baseline>,
    os: (Os, Os),
    mut paths: Option<&mut Paths>,
) {
    let empty = Manifest::default();
    let windows = os.0 == Os::Windows || os.1 == Os::Windows;
    // A name Windows can't hold moves neither way: a push to it skips the
    // file and a pull from it leaves the file in place.
    let (mine, my_repo) = files(here.unwrap_or(&empty), windows);
    let (theirs, their_repo) = files(there.unwrap_or(&empty), windows);
    let held = Held {
        both,
        // A copy with no files outside .git is far likelier new than
        // emptied on purpose; reading it as removals would empty the other.
        removals: !mine.is_empty() && !theirs.is_empty(),
        never: match (both, here, there) {
            (Some(_), Some(h), Some(t)) => {
                let (mine, theirs) = (beside(t, h, os.1), beside(h, t, os.0));
                mine.into_keys().chain(theirs.into_keys()).collect()
            }
            _ => HashSet::new(),
        },
    };
    count(t, &mine, &theirs, same, &held, paths.as_deref_mut());
    // One commit rewrites a dozen files in .git, which the preview shows as
    // one line; outvoting the project's own files with them would surprise.
    let mut repo = Tally::default();
    let mut repo_paths = paths.as_deref().map(Paths::for_repo);
    count(
        &mut repo,
        &my_repo,
        &their_repo,
        same,
        &held,
        repo_paths.as_mut(),
    );
    if repo.here > 0 {
        t.here_changed(repo.newest_here);
    }
    if repo.there > 0 {
        t.there_changed(repo.newest_there);
    }
    if let (Some(p), Some(r)) = (paths, repo_paths) {
        p.repo(r, |side, root| {
            let files = match side {
                Side::Here => &my_repo,
                Side::There => &their_repo,
            };
            let inside = format!("{root}/");
            files.keys().any(|f| *f == root || f.starts_with(&inside))
        });
    }
}

/// What the last transfer left on both sides, as `count` reads it.
struct Held<'a> {
    both: Option<&'a Baseline>,
    /// Whether a file one side lacks can count as removed there.
    removals: bool,
    /// What one side has and the other never had, as its disk can't hold it
    /// beside a name that is there. An older version sent both, and has both
    /// in its record.
    never: HashSet<&'a str>,
}

impl Held<'_> {
    /// Whether a side's copy of `rel` is still the one both held.
    fn kept(&self, rel: &str, (size, at, _): (u64, i64, bool)) -> bool {
        self.both.is_some_and(|b| b.holds(rel, size, at))
    }

    /// Whether the side that lacks `rel` removed it: both held it as `file`,
    /// the copy the other side still has. A file both never held is new,
    /// however old its time.
    fn removed(&self, rel: &str, file: (u64, i64, bool)) -> bool {
        let never = |r| self.never.contains(r);
        self.removals && self.kept(rel, file) && !above(rel).chain([rel]).any(never)
    }

    /// Whether a file one side lacks counts as new only because nothing
    /// says whether the other side removed it.
    fn unsure(&self) -> u64 {
        u64::from(self.removals && self.both.is_none())
    }
}

/// Counts each file for the side that changed, added or removed it since
/// the last transfer. Where that can't be told, as when both changed it,
/// the later time wins.
fn count(
    t: &mut Tally,
    mine: &Files,
    theirs: &Files,
    same: &HashSet<String>,
    held: &Held,
    mut paths: Option<&mut Paths>,
) {
    for (rel, &file) in mine {
        let (size, at, exec) = file;
        match theirs.get(rel) {
            Some(&their) => {
                let (their_size, their_at, their_exec) = their;
                let same_content = size == their_size && exec == their_exec && same.contains(*rel);
                if same_content || (size, at) == (their_size, their_at) {
                    continue;
                }
                // The side whose copy is still the one both held changed
                // nothing, whatever the times say.
                match (held.kept(rel, file), held.kept(rel, their)) {
                    (true, false) => {
                        t.there_changed(Some(their_at));
                        noted(&mut paths, Side::There, Edit::Changed, rel);
                    }
                    (false, true) => {
                        t.here_changed(Some(at));
                        noted(&mut paths, Side::Here, Edit::Changed, rel);
                    }
                    kept => {
                        // With a record, neither copy still being the one
                        // both held means both changed it.
                        if let (false, false, Some(_), Some(p)) =
                            (kept.0, kept.1, held.both, paths.as_deref_mut())
                        {
                            p.both_changed(rel);
                        }
                        // Equal times leave nothing to tell the newer by.
                        match at.cmp(&their_at) {
                            Ordering::Greater => {
                                t.here_changed(Some(at));
                                noted(&mut paths, Side::Here, Edit::Changed, rel);
                            }
                            Ordering::Less => {
                                t.there_changed(Some(their_at));
                                noted(&mut paths, Side::There, Edit::Changed, rel);
                            }
                            Ordering::Equal => {}
                        }
                    }
                }
            }
            None if held.removed(rel, file) => {
                t.there_changed(None);
                t.removed_there += 1;
                noted(&mut paths, Side::There, Edit::Removed, rel);
            }
            None => {
                t.here_changed(Some(at));
                t.unrecorded += held.unsure();
                noted(&mut paths, Side::Here, Edit::Added, rel);
            }
        }
    }
    for (rel, &file) in theirs {
        if mine.contains_key(rel) {
            continue;
        }
        if held.removed(rel, file) {
            t.here_changed(None);
            t.removed_here += 1;
            noted(&mut paths, Side::Here, Edit::Removed, rel);
        } else {
            let (_, at, _) = file;
            t.there_changed(Some(at));
            t.unrecorded += held.unsure();
            noted(&mut paths, Side::There, Edit::Added, rel);
        }
    }
}

/// Lists `rel` in `paths`, when a compare asked for the paths.
fn noted(paths: &mut Option<&mut Paths>, side: Side, edit: Edit, rel: &str) {
    if let Some(p) = paths.as_deref_mut() {
        p.note(side, edit, rel);
    }
}

#[cfg(test)]
#[path = "sync_count_tests.rs"]
mod tests;
