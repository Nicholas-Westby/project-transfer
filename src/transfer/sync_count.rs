//! How a sync picks its direction: count the files each side changed,
//! added or removed since the two computers' last transfer, and go from
//! the side with more.

use super::baseline::Baseline;
use super::unholdable::windows_holds;
use crate::manifest::{Kind, Manifest};
use crate::model::Direction;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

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

/// Which way a sync went, and the counts that decided it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncChoice {
    pub direction: Direction,
    /// Boxed: every preview carries a choice, and a larger one would make
    /// each transfer state as large as a preview.
    pub tally: Box<Tally>,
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
/// and one of them kept it; `windows` says either computer runs Windows.
pub fn tally_folder(
    t: &mut Tally,
    here: Option<&Manifest>,
    there: Option<&Manifest>,
    same: &HashSet<String>,
    both: Option<&Baseline>,
    windows: bool,
) {
    let empty = Manifest::default();
    // A name Windows can't hold moves neither way: a push to it skips the
    // file and a pull from it leaves the file in place.
    let (mine, my_repo) = files(here.unwrap_or(&empty), windows);
    let (theirs, their_repo) = files(there.unwrap_or(&empty), windows);
    let held = Held {
        both,
        // A copy with no files outside .git is far likelier new than
        // emptied on purpose; reading it as removals would empty the other.
        removals: !mine.is_empty() && !theirs.is_empty(),
    };
    count(t, &mine, &theirs, same, &held);
    // One commit rewrites a dozen files in .git, which the preview shows as
    // one line; outvoting the project's own files with them would surprise.
    let mut repo = Tally::default();
    count(&mut repo, &my_repo, &their_repo, same, &held);
    if repo.here > 0 {
        t.here_changed(repo.newest_here);
    }
    if repo.there > 0 {
        t.there_changed(repo.newest_there);
    }
}

/// What the last transfer left on both sides, as `count` reads it.
struct Held<'a> {
    both: Option<&'a Baseline>,
    /// Whether a file one side lacks can count as removed there.
    removals: bool,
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
        self.removals && self.kept(rel, file)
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
fn count(t: &mut Tally, mine: &Files, theirs: &Files, same: &HashSet<String>, held: &Held) {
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
                    (true, false) => t.there_changed(Some(their_at)),
                    (false, true) => t.here_changed(Some(at)),
                    // Equal times leave nothing to tell the newer by.
                    _ => match at.cmp(&their_at) {
                        Ordering::Greater => t.here_changed(Some(at)),
                        Ordering::Less => t.there_changed(Some(their_at)),
                        Ordering::Equal => {}
                    },
                }
            }
            None if held.removed(rel, file) => {
                t.there_changed(None);
                t.removed_there += 1;
            }
            None => {
                t.here_changed(Some(at));
                t.unrecorded += held.unsure();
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
        } else {
            let (_, at, _) = file;
            t.there_changed(Some(at));
            t.unrecorded += held.unsure();
        }
    }
}

impl SyncChoice {
    /// More newer changes wins. A tie goes to the side with the newest
    /// change, and anything still tied pushes.
    pub fn from_tally(tally: Tally) -> SyncChoice {
        let direction = match tally.here.cmp(&tally.there) {
            Ordering::Greater => Direction::Push,
            Ordering::Less => Direction::Pull,
            Ordering::Equal if tally.newest_there > tally.newest_here => Direction::Pull,
            Ordering::Equal => Direction::Push,
        };
        SyncChoice {
            direction,
            tally: Box::new(tally),
        }
    }

    /// One plain sentence for the preview: which way, and why.
    pub fn reason(&self, peer: &str) -> String {
        let t = &self.tally;
        let verb = match self.direction {
            Direction::Push => "push",
            Direction::Pull => "pull",
        };
        let why = match (t.here.cmp(&t.there), self.direction) {
            (Ordering::Greater, _) => {
                format!(
                    "{} newer changes here, {} on {peer}",
                    have(t.here),
                    none_or(t.there)
                )
            }
            (Ordering::Less, _) => {
                format!(
                    "{} newer changes on {peer}, {} here",
                    have(t.there),
                    none_or(t.here)
                )
            }
            (Ordering::Equal, _) if t.here == 0 => {
                "neither computer has files with newer changes".to_string()
            }
            (Ordering::Equal, Direction::Pull) => format!(
                "{} newer changes on each computer, and the newest change is on {peer}",
                have(t.here)
            ),
            (Ordering::Equal, Direction::Push) if t.newest_here > t.newest_there => format!(
                "{} newer changes on each computer, and the newest change is here",
                have(t.here)
            ),
            (Ordering::Equal, Direction::Push) => format!(
                "{} newer changes on each computer, and on a tie it pushes",
                have(t.here)
            ),
        };
        let mut said = format!("Sync chose to {verb}: {why}.");
        // A removal is inferred, not seen: the other side lacks a file both
        // held, so the user gets to check it.
        if t.removed_here + t.removed_there > 0 {
            said.push_str(&format!(
                " Removed since the last transfer: {} here, {} on {peer}.",
                none_or(t.removed_here),
                none_or(t.removed_there)
            ));
        }
        // As after an update, until the next transfer keeps one.
        if t.unrecorded > 0 {
            said.push_str(
                " There's no record yet of what both computers held after the last transfer, so \
                 files removed since then count as new. To pass removals on, push or pull \
                 instead.",
            );
        }
        said
    }

    /// Said when comparing a sync again sends it the other way.
    pub fn turned_around(&self) -> String {
        let (now, was) = match self.direction {
            Direction::Push => ("pushes", "pulling"),
            Direction::Pull => ("pulls", "pushing"),
        };
        format!(
            "Sync now {now} instead of {was}: the new ignore list changed which side has more \
             files with newer changes. Check the lists again before you confirm."
        )
    }
}

/// "1 file has", "7 files have".
fn have(n: u64) -> String {
    match n {
        1 => "1 file has".to_string(),
        n => format!("{n} files have"),
    }
}

fn none_or(n: u64) -> String {
    match n {
        0 => "none".to_string(),
        n => n.to_string(),
    }
}

#[cfg(test)]
#[path = "sync_count_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "sync_choice_tests.rs"]
mod choice_tests;
