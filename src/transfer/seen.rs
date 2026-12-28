//! A transfer that its user started from a list of files they had in front
//! of them (`listed`), with no preview after it. The two copies are compared
//! again before anything is written, and it goes ahead only where all it
//! would do was on that list. Anything else is shown first, as always.

use super::changed::Edit;
use super::listed::Listed;
use super::preview::Preview;
use crate::manifest::{Change, Kind};
use crate::model::FolderId;
use crate::plain::fold;
use std::collections::{HashMap, HashSet};

/// What was in front of its user, all of it ticked.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub files: Vec<Listed>,
    /// Whether it said that the description goes too.
    pub description: bool,
    /// It chose one copy over the other, so the preview always shows.
    pub review: bool,
}

/// Said over the preview of a transfer that would do something else.
pub const DIFFERS: &str = "This isn't quite the list you had in front of you, so nothing was \
                           copied. Look it over, then go ahead.";

impl Seen {
    /// Whether `p` does what this shows and nothing more: each file as it
    /// was listed, and besides them only empty folders and the times of
    /// files whose content is the same on both computers.
    pub fn covers(&self, p: &Preview) -> bool {
        let plain =
            !self.review && p.link.is_none() && p.warnings.is_empty() && !p.request.send_everything;
        if !plain || (p.description && !self.description) || p.all_unticked() || p.is_empty() {
            return false;
        }
        let mut met = 0;
        for f in &p.folders {
            // A folder's first place is for its user to see, also where it
            // is there already.
            let settled = f.dest_set_up && !f.dest_will_be_created && !f.unclaimed;
            if !settled || !f.skipped.is_empty() || renames(f) {
                return false;
            }
            if f.replaced.iter().any(|r| !f.keeps(r)) {
                return false;
            }
            let listed = self.of(f.folder);
            // Lines that stand for more than one change count once.
            let mut lumps = Vec::new();
            for c in f.chosen() {
                let rel = c.rel();
                // Changed on the other computer meanwhile, or never known
                // to have been on this one.
                if f.newer.contains(rel) || f.unproven.contains(rel) {
                    return false;
                }
                let fits = match c {
                    Change::TimestampOnly(_) => continue,
                    Change::Add(e) if e.kind == Kind::Dir => continue,
                    // All of a repository, or what stands in its place.
                    Change::RemoveDir { .. } | Change::RemoveFile(_) | Change::Replace { .. }
                        if repository(rel) == Some(rel) =>
                    {
                        false
                    }
                    _ if repository(rel).is_some() => {
                        let root = repository(rel).unwrap_or_default();
                        if listed.contains_key(root) && !lumps.contains(&root) {
                            lumps.push(root);
                            met += 1;
                        }
                        listed.contains_key(root)
                    }
                    Change::RemoveDir { files, ignored, .. } => {
                        let inside = format!("{rel}/");
                        let gone = |(r, e): &(&&str, &Edit)| {
                            r.starts_with(&inside) && **e == Edit::Removed
                        };
                        let known = listed.iter().filter(gone).count() as u64;
                        met += known;
                        *ignored == 0 && known == *files
                    }
                    Change::Replace { .. } => false,
                    // Its content isn't in the list, so neither is a link.
                    Change::Add(e) => counted(&mut met, &listed, rel, e, Edit::Added),
                    Change::Update { entry, .. } => {
                        counted(&mut met, &listed, rel, entry, Edit::Changed)
                    }
                    Change::RemoveFile(_) => {
                        let fits = listed.get(rel) == Some(&Edit::Removed);
                        met += u64::from(fits);
                        fits
                    }
                };
                if !fits {
                    return false;
                }
            }
        }
        met == self.files.len() as u64
    }

    /// The files among these that `p` could only remove with others in
    /// their folder that aren't: ticked, they would take those along.
    pub fn held_back(&self, p: &Preview) -> Vec<(FolderId, String)> {
        let mut held = Vec::new();
        for f in &p.folders {
            let listed = self.of(f.folder);
            for c in &f.plan.changes {
                let Change::RemoveDir { files, ignored, .. } = c else {
                    continue;
                };
                let inside = format!("{}/", c.rel());
                let mine: Vec<&str> = listed
                    .keys()
                    .filter(|r| r.starts_with(&inside))
                    .copied()
                    .collect();
                if mine.len() as u64 != *files || *ignored > 0 {
                    held.extend(mine.into_iter().map(|r| (f.folder, r.to_owned())));
                }
            }
        }
        held
    }

    fn of(&self, folder: FolderId) -> HashMap<&str, Edit> {
        let files = self.files.iter().filter(|l| l.folder == folder);
        files.map(|l| (l.rel.as_str(), l.edit)).collect()
    }
}

/// Whether a name goes while another that reads the same but for its case or
/// how its accents are spelled stays unticked. Where the disk holds the two
/// for one, writing the first would take the second's place, and removing it
/// would take the only copy.
fn renames(f: &super::preview::FolderPreview) -> bool {
    let left: HashSet<String> = f.unticked.iter().map(|r| fold(r)).collect();
    let mut chosen = f.chosen();
    !left.is_empty() && chosen.any(|c| left.contains(&fold(c.rel())))
}

/// Whether the file `e` at `rel` was listed as `edit`; counts it if so.
fn counted(
    met: &mut u64,
    listed: &HashMap<&str, Edit>,
    rel: &str,
    e: &crate::manifest::Entry,
    edit: Edit,
) -> bool {
    let fits = matches!(e.kind, Kind::File { .. }) && listed.get(rel) == Some(&edit);
    *met += u64::from(fits);
    fits
}

/// The path up to its `.git`, which a list has in place of what is in it.
fn repository(rel: &str) -> Option<&str> {
    let mut end = 0;
    for part in rel.split('/') {
        let from = end;
        end = from + part.len();
        if part == ".git" {
            return Some(&rel[..end]);
        }
        end += 1;
    }
    None
}

#[cfg(test)]
#[path = "seen_tests.rs"]
mod tests;
