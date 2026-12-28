//! Which files each computer changed since the two computers' last
//! transfer, by path, as a check for changes counts them
//! (`sync_count::count`). A compare through the control API lists them.

use super::check::Side;
use super::listed::Listing;
use std::collections::BTreeSet;

/// What a side did to a file since the last transfer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    Added,
    Changed,
    Removed,
}

/// The files each side added, changed or removed since the two
/// computers' last transfer, each by its folder's name and its path in
/// that folder, as `app/src/main.rs`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Paths {
    /// The name of the folder being counted, which starts each path.
    pub(crate) folder: String,
    pub here: Edits,
    pub there: Edits,
    /// Files both computers changed or added since their last transfer.
    /// Each is also listed for the side whose copy is later, as Sync counts
    /// it, and a transfer either way replaces the other side's copy.
    pub on_both: Vec<String>,
    /// For a check, which lists the files here and nowhere else.
    pub(crate) listing: Option<Listing>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Edits {
    pub added: Vec<String>,
    pub changed: Vec<String>,
    pub removed: Vec<String>,
}

impl Edits {
    /// How many are listed.
    pub fn count(&self) -> usize {
        self.added.len() + self.changed.len() + self.removed.len()
    }

    fn push(&mut self, edit: Edit, path: String) {
        match edit {
            Edit::Added => self.added.push(path),
            Edit::Changed => self.changed.push(path),
            Edit::Removed => self.removed.push(path),
        }
    }

    fn all(&self) -> impl Iterator<Item = &String> {
        self.added.iter().chain(&self.changed).chain(&self.removed)
    }

    fn sort(&mut self) {
        self.added.sort();
        self.changed.sort();
        self.removed.sort();
    }
}

impl Paths {
    /// Lists a file of the folder for the side that changed it.
    pub(super) fn note(&mut self, side: Side, edit: Edit, rel: &str) {
        if let Some(l) = &mut self.listing {
            return l.push(side, edit, rel);
        }
        let path = self.path(rel);
        match side {
            Side::Here => self.here.push(edit, path),
            Side::There => self.there.push(edit, path),
        }
    }

    /// Lists a file of the folder that both sides changed.
    pub(super) fn both_changed(&mut self, rel: &str) {
        if let Some(l) = &mut self.listing {
            return l.push_both(rel);
        }
        let path = self.path(rel);
        self.on_both.push(path);
    }

    /// An empty list for the same folder, for its repository files.
    pub(super) fn for_repo(&self) -> Paths {
        Paths {
            folder: self.folder.clone(),
            ..Default::default()
        }
    }

    /// Takes in what `repo` listed of the folder's repository files: one
    /// change of each `.git` folder a side changed something in, as the
    /// count and the preview take a repository's own files as one. `there`
    /// says whether a side has any file of the one at a path in the folder.
    pub(super) fn repo(&mut self, repo: Paths, there: impl Fn(Side, &str) -> bool) {
        if let Some(l) = &mut self.listing {
            let inside = format!("{}/", self.folder);
            let rel = |root: &String| root.strip_prefix(&inside).unwrap_or(root).to_owned();
            for root in roots(repo.on_both.iter()) {
                l.push_both(&rel(&root));
            }
            for (side, edits) in [(Side::Here, &repo.here), (Side::There, &repo.there)] {
                for root in roots(edits.all()) {
                    let root = rel(&root);
                    let edit = match there(side, &root) {
                        true => Edit::Changed,
                        false => Edit::Removed,
                    };
                    l.push(side, edit, &root);
                }
            }
            return;
        }
        self.here.changed.extend(roots(repo.here.all()));
        self.there.changed.extend(roots(repo.there.all()));
        self.on_both.extend(roots(repo.on_both.iter()));
    }

    /// Puts each list in path order.
    pub fn sort(&mut self) {
        self.here.sort();
        self.there.sort();
        self.on_both.sort();
    }

    fn path(&self, rel: &str) -> String {
        format!("{}/{rel}", self.folder)
    }
}

/// The `.git` folders, or `.git` files, that `paths` are in, each once.
fn roots<'a>(paths: impl Iterator<Item = &'a String>) -> BTreeSet<String> {
    paths.filter_map(|p| root(p)).collect()
}

/// `path` up to its first `.git` part after the folder's name.
fn root(path: &str) -> Option<String> {
    let parts: Vec<&str> = path.split('/').collect();
    let at = parts.iter().skip(1).position(|p| *p == ".git")? + 1;
    Some(parts[..=at].join("/"))
}

#[cfg(test)]
#[path = "changed_tests.rs"]
mod tests;
