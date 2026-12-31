//! What a pass moved and what it left alone, file by file: for the lines of
//! its output, and for the lists on the project's page.

use super::super::Failure;
use super::super::changed::Edit;
use super::super::chosen::repository;
use super::super::listed::{Listed, Listing};
use super::super::preview::{FolderPreview, Preview, under_any};
use super::super::replaced::above;
use super::Passed;
use crate::manifest::{Change, Kind};
use crate::model::{Direction, FolderId};
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};

/// A file that went, or a folder that was removed with what was in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Went {
    pub folder: FolderId,
    /// The folder's name, where the project has several.
    pub place: Option<String>,
    /// A folder's path ends with a slash.
    pub rel: String,
    pub edit: Edit,
    /// How many files went with it, itself included. An empty folder counts
    /// as one.
    pub files: u64,
}

impl Went {
    /// Its path, from the project's folder on where there are several.
    pub fn path(&self) -> String {
        match &self.place {
            Some(name) => format!("{name}/{}", self.rel),
            None => self.rel.clone(),
        }
    }
}

/// A name that one of the two disks can't hold, such as `a:b.txt` on Windows
/// or `readme.md` beside `README.md` there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unheld {
    /// As `Went::path`.
    pub path: String,
    /// The sending computer has it, and the other one can't. Else it stays
    /// on the receiving one, which it can't go from either.
    pub sent: bool,
    /// A full sentence, as a preview gives it.
    pub why: String,
}

/// What a pass's preview says of such names, by folder and path.
#[derive(Default)]
pub(super) struct Names(HashMap<(FolderId, String), Unheld>);

impl Names {
    /// `listing` also has the project's folders that the pass leaves out.
    pub(super) fn of(folders: &[FolderPreview], listing: &Listing) -> Names {
        let mut all = HashMap::new();
        for f in folders {
            let path = |rel: &str| match listing.place(f.folder) {
                Some(name) => format!("{name}/{rel}"),
                None => rel.to_owned(),
            };
            // One that both have, as neither can send it, should have gone.
            for (sent, names) in [(false, &f.left_in_place), (true, &f.skipped)] {
                all.extend(names.iter().map(|(rel, why)| {
                    let (path, why) = (path(rel), why.clone());
                    ((f.folder, rel.clone()), Unheld { path, sent, why })
                }));
            }
        }
        Names(all)
    }

    fn has(&self, l: &Listed) -> bool {
        self.0.contains_key(&(l.folder, l.rel.clone()))
    }

    /// Those to tell of: all that should have gone, but not what is in a
    /// folder that couldn't, and of the receiving computer's what `listed`
    /// has as its change, or it would be told to be one that can go.
    fn told(self, listed: &[Listed]) -> Vec<Unheld> {
        let changed: HashSet<_> = listed.iter().map(|l| (l.folder, &*l.rel)).collect();
        let within = |(folder, rel): &(FolderId, String)| {
            above(rel).any(|top| self.0.contains_key(&(*folder, top.to_owned())))
        };
        let told = self
            .0
            .iter()
            .filter(|(at, name)| !within(at) && (name.sent || changed.contains(&(at.0, &*at.1))));
        let mut told: Vec<Unheld> = told.map(|(_, name)| name.clone()).collect();
        told.sort_by(|a, b| a.path.cmp(&b.path));
        told
    }
}

/// The lines of a pass's preview that go.
pub(super) struct Lines {
    all: Vec<Line>,
}

struct Line {
    folder: FolderId,
    name: String,
    /// `Went::place`.
    place: Option<String>,
    rel: String,
    /// The name it had there, which only the list has a line for.
    over: Option<String>,
    edit: Edit,
    /// It removes a folder with this many files.
    folder_of: Option<u64>,
}

impl Lines {
    /// `listing` also has the project's folders that the pass leaves out.
    pub(super) fn of(p: &Preview, listing: &Listing) -> Lines {
        let mut all = Vec::new();
        for f in &p.folders {
            let place = listing.place(f.folder).map(str::to_owned);
            for c in f.chosen() {
                let edit = match c {
                    Change::TimestampOnly(_) => continue,
                    Change::Add(e) if e.kind == Kind::Dir => continue,
                    Change::Add(_) => Edit::Added,
                    Change::Update { .. } | Change::Replace { .. } => Edit::Changed,
                    Change::RemoveFile(_) | Change::RemoveDir { .. } => Edit::Removed,
                };
                all.push(Line {
                    folder: f.folder,
                    name: f.name.clone(),
                    place: place.clone(),
                    rel: c.rel().to_owned(),
                    over: f.over.get(c.rel()).cloned(),
                    edit,
                    folder_of: match c {
                        Change::RemoveDir { files, .. } => Some(*files),
                        _ => None,
                    },
                });
            }
        }
        Lines { all }
    }

    /// Those that arrived. A repository is one, whatever went in it.
    pub(super) fn went(&self, failed: &[Failure]) -> Vec<Went> {
        let mut repositories: HashMap<(FolderId, &str), usize> = HashMap::new();
        let mut all: Vec<Went> = Vec::new();
        for l in self.all.iter().filter(|l| !l.failed(failed)) {
            let place = l.place.clone();
            let files = l.folder_of.unwrap_or(1).max(1);
            let (rel, edit) = match repository(&l.rel) {
                Some(root) => match repositories.entry((l.folder, root)) {
                    Entry::Occupied(at) => {
                        all[*at.get()].files += files;
                        continue;
                    }
                    Entry::Vacant(new) => {
                        new.insert(all.len());
                        (format!("{root}/"), Edit::Changed)
                    }
                },
                None if l.folder_of.is_some() => (format!("{}/", l.rel), l.edit),
                None => (l.rel.clone(), l.edit),
            };
            all.push(Went {
                folder: l.folder,
                place,
                rel,
                edit,
                files,
            });
        }
        all
    }

    /// The files of `listing` that are in line now.
    pub(super) fn gone(&self, listing: &Listing, failed: &[Failure]) -> Vec<Listed> {
        let mut went: BTreeMap<FolderId, (HashSet<&str>, HashSet<&str>)> = BTreeMap::new();
        for l in self.all.iter().filter(|l| !l.failed(failed)) {
            let (files, folders) = went.entry(l.folder).or_default();
            files.insert(repository(&l.rel).unwrap_or(&l.rel));
            files.extend(l.over.as_deref());
            if l.folder_of.is_some() {
                folders.insert(&l.rel);
            }
        }
        let gone = |l: &&Listed| {
            went.get(&l.folder).is_some_and(|(files, folders)| {
                files.contains(&*l.rel) || above(&l.rel).any(|p| folders.contains(p))
            })
        };
        let all = listing.here.iter().chain(&listing.there);
        all.filter(gone).cloned().collect()
    }
}

impl Line {
    fn failed(&self, all: &[Failure]) -> bool {
        let mut here = all.iter().filter(|f| f.folder == self.name);
        here.any(|f| under_any(&self.rel, |p| p == f.rel))
    }
}

/// Notes in `p` what still differs in `folders` and stays so. What stays for
/// its name alone is none that both changed.
pub(super) fn left(p: &mut Passed, direction: Direction, folders: &[FolderId], names: Names) {
    let gone: HashSet<_> = p.gone.iter().map(|l| (l.folder, &*l.rel)).collect();
    let name = |id| p.listing.folders.iter().find(|(f, _)| *f == id);
    // What failed is tried again, with all that is in it.
    let fails = |l: &Listed| {
        let mut all = p.summary.failures.iter();
        let here = |f: &Failure| name(l.folder).is_some_and(|(_, n)| *n == f.folder);
        all.any(|f| here(f) && under_any(&l.rel, |p| p == f.rel))
    };
    let stays = |l: &&Listed| {
        let there = folders.contains(&l.folder) && !gone.contains(&(l.folder, &*l.rel));
        there && !fails(l) && !names.has(l)
    };
    let (own, others) = match direction {
        Direction::Push => (&p.listing.here, &p.listing.there),
        Direction::Pull => (&p.listing.there, &p.listing.here),
    };
    let both = p.listing.both.iter().map(|(l, _)| l);
    let clashes: Vec<Listed> = both.chain(own).filter(stays).cloned().collect();
    let others = others.iter().filter(stays).cloned();
    let left = clashes.iter().cloned().chain(others).collect();
    let unheld = match direction {
        Direction::Push => names.told(&p.listing.there),
        Direction::Pull => names.told(&p.listing.here),
    };
    (p.left, p.clashes, p.unheld) = (left, clashes, unheld);
}

#[cfg(test)]
#[path = "went_tests.rs"]
pub(super) mod tests;
