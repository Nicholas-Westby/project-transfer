//! What a pass had under way as it broke off. Whether that went all the same
//! the next look tells, and the next pass that comes to its end says so.

use super::super::baseline::print_of;
use super::super::chosen::repository;
use super::{Edit, Passed, Went};
use crate::manifest::{Entry, Manifest};
use crate::model::FolderId;
use std::collections::{HashMap, HashSet};

/// What a pass asked for in one folder.
#[derive(Clone, Debug, Default)]
pub(in crate::transfer) struct Asked {
    /// Each file that was sent, as it was then: it can change after the look.
    pub(in crate::transfer) files: HashMap<String, u64>,
    /// What was to go, a folder with a slash at its end, and how many files
    /// that is.
    pub(in crate::transfer) gone: HashMap<String, u64>,
}

/// Something of it, by its path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Late {
    pub(super) folder: FolderId,
    pub(super) rel: String,
    /// How many files went with it, unless it is one that arrived.
    pub(super) gone: Option<u64>,
    /// A look found it done. The rest of a folder that went in part goes with
    /// the next pass, which tells of all of it.
    pub(super) done: bool,
}

impl Late {
    /// It is a file that arrived.
    pub(super) fn came(&self) -> bool {
        self.gone.is_none()
    }
}

impl Asked {
    /// Those of its files that `to` has by now.
    pub(super) fn came<'a>(&'a self, to: &'a Manifest) -> impl Iterator<Item = &'a Entry> {
        let sent = |e: &&Entry| {
            self.files
                .get(&e.rel)
                .is_some_and(|m| print_of(e) == Some(*m))
        };
        to.entries.iter().filter(sent)
    }

    /// What was to go, with whether `to` has none of it any more.
    pub(super) fn went(&self, folder: FolderId, to: &Manifest) -> Vec<Late> {
        if self.gone.is_empty() {
            return Vec::new();
        }
        let there: HashSet<&str> = to.entries.iter().map(|e| e.rel.as_str()).collect();
        let went = self.gone.iter().map(|(rel, files)| Late {
            folder,
            rel: rel.clone(),
            gone: Some(*files),
            done: !there.contains(rel.trim_end_matches('/')),
        });
        went.collect()
    }
}

/// Adds to `p` what the ones before it did that broke off.
pub(super) fn told(p: &mut Passed, mut all: Vec<Late>) {
    // Several can have had a part in what one of them ended.
    all.sort_by_key(|l| !l.done);
    for l in all {
        // A repository is one, whatever went in it.
        let (rel, gone) = match repository(&l.rel) {
            Some(root) => (format!("{root}/"), None),
            None => (l.rel, l.gone),
        };
        let mut went = p.went.iter_mut();
        if let Some(w) = went.find(|w| w.folder == l.folder && w.rel == rel) {
            // The rest of a folder, or a file that went once more since.
            if let (Some(files), Edit::Removed) = (gone, w.edit) {
                w.files = w.files.max(files);
            }
            continue;
        }
        if !l.done {
            continue;
        }
        let edit = match gone {
            Some(_) => {
                p.summary.removed += 1;
                Edit::Removed
            }
            None => {
                p.summary.files += 1;
                Edit::Changed
            }
        };
        p.went.push(Went {
            folder: l.folder,
            place: p.listing.place(l.folder).map(str::to_owned),
            rel,
            edit,
            files: gone.unwrap_or(1),
        });
    }
}

#[cfg(test)]
#[path = "broke_tests.rs"]
mod tests;
