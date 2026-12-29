//! A transfer that its user started from a list of files they had in front
//! of them (`listed`). The two copies are compared again before anything is
//! written, and what they had ticked there is what goes (`ticks`): at once
//! where that is still all it would do. Anything else is shown first, as
//! always.

use super::changed::Edit;
use super::chosen::repository;
use super::listed::Listed;
use super::preview::{FolderPreview, Preview};
use crate::manifest::{Change, Entry, Kind};
use crate::model::FolderId;
use crate::plain::fold;
use std::collections::{HashMap, HashSet};

mod ticks;

use ticks::Before;

/// What was in front of its user.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The files that were ticked.
    pub files: Vec<Listed>,
    /// The ones beside them that weren't, which stay as they are.
    pub left: Vec<Listed>,
    /// Whether it said that the description goes too.
    pub description: bool,
    /// Not all of it was in sight, so the preview always shows.
    pub review: bool,
    /// Its computer changed more than the list has room for, and all of
    /// that goes too.
    pub cut: bool,
    /// One copy of a file that both changed was chosen over the other, also
    /// if that is the newer one. The preview always shows.
    pub over: bool,
}

/// Said over the preview of a transfer that would do something else.
pub const DIFFERS: &str = "This isn't quite the list you had in front of you, so nothing was \
                           copied. Look it over, then go ahead.";

impl Seen {
    /// Whether `p` can run without anyone looking at it: it does what this
    /// shows, and there is nothing more to say of it.
    pub fn covers(&self, p: &Preview) -> bool {
        let chosen = p.request.only_chosen;
        let plain = p.link.is_none() && p.warnings.is_empty() && !p.request.send_everything;
        // A folder's first place is for its user to see, also where it is
        // there already. What can't be copied was never listed, so nobody
        // chose it.
        let settled = |f: &FolderPreview| {
            let alone = chosen && f.chosen().next().is_none();
            alone || f.is_there() && !f.unclaimed && (chosen || f.skipped.is_empty())
        };
        !self.review && !self.over && plain && p.folders.iter().all(settled) && self.matches(p)
    }

    /// Whether `p` does what this shows and nothing more: each file as it
    /// was listed, and besides them only empty folders and the times of
    /// files whose content is the same on both computers.
    pub fn matches(&self, p: &Preview) -> bool {
        if (p.description && !self.description) || !p.does_something() {
            return false;
        }
        let mut met = Met::default();
        // A transfer of chosen files leaves such a folder alone.
        let idle = |f: &FolderPreview| p.request.only_chosen && f.chosen().next().is_none();
        let mut busy = p.folders.iter().filter(|f| !idle(f));
        busy.all(|f| self.fits(f, &mut met)) && self.files.iter().all(|l| met.has(l))
    }

    /// Whether all that goes in `f` was listed. Notes in `met` what did.
    fn fits<'a>(&self, f: &'a FolderPreview, met: &mut Met<'a>) -> bool {
        if renames(f) || f.replaced.iter().any(|r| !f.keeps(r)) {
            return false;
        }
        let (listed, before) = (self.of(f.folder), Before::of(f));
        let file = |e: &Entry| matches!(e.kind, Kind::File { .. });
        f.chosen().all(|c| {
            let rel = c.rel();
            // Changed on the other computer meanwhile, or never known to
            // have been on this one.
            if f.newer.contains(rel) || f.unproven.contains(rel) {
                return false;
            }
            let was = |rel: &str, edit| listed.get(rel) == Some(&edit);
            let mut one = |rel: &'a str, fits: bool| {
                met.files.insert((f.folder, rel));
                fits
            };
            match c {
                Change::TimestampOnly(_) => true,
                Change::Add(e) if e.kind == Kind::Dir => true,
                // All of a repository, or what stands in its place.
                Change::RemoveDir { .. } | Change::RemoveFile(_) | Change::Replace { .. }
                    if repository(rel) == Some(rel) =>
                {
                    false
                }
                _ if repository(rel).is_some() => {
                    let root = repository(rel).unwrap_or_default();
                    one(root, listed.contains_key(root))
                }
                Change::RemoveDir { ignored: 0, .. } => before
                    .taken(c)
                    .is_some_and(|mut all| all.all(|r| one(r, was(r, Edit::Removed)))),
                Change::RemoveDir { .. } | Change::Replace { .. } => false,
                Change::RemoveFile(_) => one(rel, was(rel, Edit::Removed)),
                // Its content isn't in the list, so neither is a link.
                Change::Update { entry, .. } => one(rel, file(entry) && was(rel, Edit::Changed)),
                Change::Add(e) => {
                    // The name it is written over was to go too.
                    let over = f.over.get(rel);
                    let renamed = over.is_none_or(|old| was(old, Edit::Removed));
                    let fits = one(rel, renamed && file(e) && was(rel, Edit::Added));
                    met.names.insert((f.folder, fold(rel)));
                    fits
                }
            }
        })
    }

    fn of(&self, folder: FolderId) -> HashMap<&str, Edit> {
        let files = self.files.iter().filter(|l| l.folder == folder);
        files.map(|l| (l.rel.as_str(), l.edit)).collect()
    }
}

/// What was listed and goes.
#[derive(Default)]
struct Met<'a> {
    files: HashSet<(FolderId, &'a str)>,
    /// The names that are added, whatever their case and spelling.
    names: HashSet<(FolderId, String)>,
}

impl Met<'_> {
    /// Whether `l` is done. An old name has no line of its own where the
    /// disk holds it for the one that is added: it goes with that.
    fn has(&self, l: &Listed) -> bool {
        let renamed = || self.names.contains(&(l.folder, fold(&l.rel)));
        self.files.contains(&(l.folder, l.rel.as_str())) || l.edit == Edit::Removed && renamed()
    }
}

/// Whether a name goes while another that reads the same but for its case or
/// how its accents are spelled stays unticked. Where the disk holds the two
/// for one, writing the first would take the second's place, and removing it
/// would take the only copy.
fn renames(f: &FolderPreview) -> bool {
    let left: HashSet<String> = f.unticked.iter().map(|r| fold(r)).collect();
    let mut chosen = f.chosen();
    !left.is_empty() && chosen.any(|c| left.contains(&fold(c.rel())))
}

#[cfg(test)]
#[path = "seen_tests.rs"]
mod tests;
