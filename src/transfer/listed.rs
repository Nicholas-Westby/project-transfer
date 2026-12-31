//! The files a check for changes counted, by folder and path, for the
//! window to show before anything is compared again: what this computer
//! changed, what the other one changed and what both did.

use super::changed::Edit;
use super::check::Side;
use super::chosen::repository;
use super::replaced::above;
use crate::model::FolderId;
use std::collections::HashSet;

/// How many files a list holds at most. A project that was never sent can
/// have any number, and nobody reads that many: with more, the window says
/// how many there are and has its user look at the preview.
pub const MOST: usize = 500;

/// A file that differs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub folder: FolderId,
    /// Its path in that folder, or a repository's `.git` for all in it.
    pub rel: String,
    pub edit: Edit,
}

/// What a check found, file by file. A file both computers changed is in
/// `both` alone, though the count has it for the side whose copy is later.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    /// Each folder of the project that was compared, with its name.
    pub folders: Vec<(FolderId, String)>,
    pub here: Vec<Listed>,
    pub there: Vec<Listed>,
    /// Files both changed, each with the side whose copy is later, if
    /// either is.
    pub both: Vec<(Listed, Option<Side>)>,
    /// Some that this computer changed were left out, as there were more
    /// than `MOST`.
    pub cut_here: bool,
    /// The same, of what the other one changed.
    pub cut_there: bool,
    /// Whether a record of the last transfer said which computer changed
    /// what. Without one, a file counts for the side whose copy is later.
    pub recorded: bool,
}

impl Listing {
    /// The files that follow are in this folder.
    pub(super) fn start(&mut self, folder: FolderId, name: &str) {
        self.folders.push((folder, name.to_owned()));
    }

    fn entry(&self, rel: &str, edit: Edit) -> Option<Listed> {
        let (folder, _) = self.folders.last()?;
        Some(Listed {
            folder: *folder,
            rel: rel.to_owned(),
            edit,
        })
    }

    pub(super) fn push(&mut self, side: Side, edit: Edit, rel: &str) {
        let entry = self.entry(rel, edit);
        let (list, cut) = match side {
            Side::Here => (&mut self.here, &mut self.cut_here),
            Side::There => (&mut self.there, &mut self.cut_there),
        };
        match entry.filter(|_| list.len() < MOST) {
            Some(e) => list.push(e),
            None => *cut = true,
        }
    }

    pub(super) fn push_both(&mut self, rel: &str) {
        match self
            .entry(rel, Edit::Changed)
            .filter(|_| self.both.len() < MOST)
        {
            Some(e) => self.both.push((e, None)),
            // It stays in the list of a side, as if only that one had
            // changed it.
            None => (self.cut_here, self.cut_there) = (true, true),
        }
    }

    /// Once every folder was counted: takes what both changed off the two
    /// sides, and puts each list in order. Returns how many were counted
    /// for each side: a repository in which each changed other files.
    pub(super) fn finish(&mut self) -> u64 {
        let of = |l: &Listed| (l.folder, l.rel.clone());
        let side = |list: &[Listed]| list.iter().map(of).collect::<HashSet<_>>();
        let (here, there) = (side(&self.here), side(&self.there));
        let known: HashSet<_> = self.both.iter().map(|(l, _)| of(l)).collect();
        let twice: Vec<Listed> = self
            .here
            .iter()
            .filter(|l| there.contains(&of(l)))
            .cloned()
            .collect();
        for l in &twice {
            if !known.contains(&of(l)) {
                self.both.push((l.clone(), None));
            }
        }
        for (l, later) in &mut self.both {
            *later = match of(l) {
                at if here.contains(&at) => Some(Side::Here),
                at if there.contains(&at) => Some(Side::There),
                _ => None,
            };
        }
        let both: HashSet<_> = self.both.iter().map(|(l, _)| of(l)).collect();
        let places: Vec<FolderId> = self.folders.iter().map(|(id, _)| *id).collect();
        let order = |l: &Listed| {
            let at = places.iter().position(|f| *f == l.folder);
            (at, l.rel.clone())
        };
        for list in [&mut self.here, &mut self.there] {
            list.retain(|l| !both.contains(&of(l)));
            list.sort_by_cached_key(order);
        }
        self.both.sort_by_cached_key(|(l, _)| order(l));
        twice.len() as u64
    }

    /// The name of `folder`, where the project has several.
    pub fn place(&self, folder: FolderId) -> Option<&str> {
        let mut at = self.folders.iter().filter(|(id, _)| *id == folder);
        let (_, name) = at.next().filter(|_| self.folders.len() > 1)?;
        Some(name)
    }

    /// Takes `files` off, which a transfer brought in line. Returns how
    /// many it took off this computer's changes and off the other one's.
    pub fn take_off(&mut self, files: &[Listed]) -> (u64, u64) {
        let gone: HashSet<_> = files.iter().map(|l| (l.folder, l.rel.as_str())).collect();
        let off = |list: &mut Vec<Listed>| {
            let had = list.len();
            list.retain(|l| !gone.contains(&(l.folder, l.rel.as_str())));
            (had - list.len()) as u64
        };
        (off(&mut self.here), off(&mut self.there))
    }

    /// Those that only one computer changed and that `paths` bring in line,
    /// each a file, a folder that went or something in a repository.
    pub fn among(&self, paths: &[(FolderId, String)]) -> Vec<Listed> {
        let paths: HashSet<(FolderId, &str)> = paths
            .iter()
            .map(|(folder, rel)| (*folder, repository(rel).unwrap_or(rel)))
            .collect();
        let is_among = |l: &&Listed| {
            let mut all = std::iter::once(&*l.rel).chain(above(&l.rel));
            all.any(|rel| paths.contains(&(l.folder, rel)))
        };
        let both = self.here.iter().chain(&self.there);
        both.filter(is_among).cloned().collect()
    }

    pub fn is_empty(&self) -> bool {
        let cut = self.cut_here || self.cut_there;
        self.here.is_empty() && self.there.is_empty() && self.both.is_empty() && !cut
    }

    /// Of a count that has a file both changed for the side whose copy is
    /// later, how many it is for `side`.
    pub fn counted_twice(&self, side: Side) -> u64 {
        self.both.iter().filter(|(_, s)| *s == Some(side)).count() as u64
    }
}

#[cfg(test)]
#[path = "listed_tests.rs"]
mod tests;
