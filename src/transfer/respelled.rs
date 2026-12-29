//! Names that are new to the receiving computer although its disk has them,
//! spelled another way: what is written goes over what is there, so the two
//! are one line of a plan, and what becomes of that line becomes of the file.

use super::clashes::on_disk;
use super::replaced::above;
use crate::manifest::{Entry, Kind, Manifest};
use crate::model::Os;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The names that `src` has and `dst` doesn't have to the letter, by what the
/// disk that holds `dst` makes of them. Where `dst` has one of them to the
/// letter and another spelling of it too, that disk tells the two apart, and
/// each is a name of its own.
pub(super) struct New<'a> {
    os: Os,
    names: HashMap<String, &'a Entry>,
}

impl<'a> New<'a> {
    /// Of those that `goes` says are copied.
    pub(super) fn of(
        src: &'a Manifest,
        dst: &Manifest,
        os: Os,
        goes: impl Fn(&str) -> bool,
    ) -> New<'a> {
        let mut names = HashMap::new();
        if os.ignores_case() {
            let there: HashSet<&str> = dst.entries.iter().map(|e| e.rel.as_str()).collect();
            let new = src.entries.iter();
            let new = new.filter(|e| !there.contains(e.rel.as_str()) && goes(&e.rel));
            names.extend(new.map(|e| (on_disk(&e.rel, os), e)));
        }
        New { os, names }
    }

    /// What is written over `rel`, a name of `dst`'s.
    pub(super) fn over(&self, rel: &str) -> Option<&'a Entry> {
        if self.names.is_empty() {
            return None;
        }
        self.names.get(&on_disk(rel, self.os)).copied()
    }

    /// `rel` as `dst` spells it once the folders above it have taken the
    /// spelling of `src`.
    pub(super) fn soon(&self, rel: &str) -> String {
        let renamed =
            above(rel).find_map(|a| Some(format!("{}{}", self.over(a)?.rel, &rel[a.len()..])));
        renamed.unwrap_or_else(|| rel.to_string())
    }
}

/// The new names whose old spelling the receiving computer goes on using
/// until it is told that that one goes, each with the old one. By itself it
/// only sees to the case of a file's or folder's name, and earlier versions
/// do so by `str::to_lowercase`.
pub type Renamed = BTreeMap<String, String>;

/// Notes in `renamed` that `new` is written over `old`, where that has to be
/// told.
pub(super) fn note(renamed: &mut Renamed, new: &Entry, old: &str) {
    let name = |rel: &str| rel.rsplit('/').next().unwrap_or(rel).to_lowercase();
    if matches!(new.kind, Kind::Symlink { .. }) || name(&new.rel) != name(old) {
        renamed.insert(new.rel.clone(), old.to_string());
    }
}
