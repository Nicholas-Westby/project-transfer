//! Transferring some of what differs: the lines of a preview ticked and
//! unticked, and the paths a program names. Whatever is left out stays as
//! it is on both computers, and stays in the record of what both held, so
//! that a later transfer still tells which of them changed it.

use super::preview::{FolderPreview, Preview, under_any};
use super::replaced::above;
use crate::manifest::{Change, Kind};
use std::collections::BTreeSet;

/// Folders whose changes a preview shows as one line: a repository's files
/// change with every commit and only make sense together.
const LUMPED: &[&str] = &[".git"];

/// The folder whose one line stands for the change at `rel`, if it has none
/// of its own.
pub fn lump(rel: &str) -> Option<&'static str> {
    LUMPED
        .iter()
        .find(|n| rel == **n || rel.strip_prefix(**n).is_some_and(|r| r.starts_with('/')))
        .copied()
}

/// The path up to its `.git`, wherever that is: what is in a repository
/// only makes sense together.
pub(super) fn repository(rel: &str) -> Option<&str> {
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

/// The path of the line a preview has for the change at `rel`.
pub(super) fn line_of(rel: &str) -> &str {
    lump(rel).unwrap_or(rel)
}

/// Whether `folder` is one of those `rel` is in.
fn holds(folder: &str, rel: &str) -> bool {
    rel.strip_prefix(folder).is_some_and(|r| r.starts_with('/'))
}

impl FolderPreview {
    /// Unticks the line at `rel`. A folder that takes a file's place goes
    /// out with the last file ticked in it: ticking one ticked the folder.
    pub fn untick(&mut self, rel: &str) {
        self.unticked.insert(rel.to_owned());
        let replaces = |c: &&Change| matches!(c, Change::Replace { .. }) && holds(c.rel(), rel);
        let over = self.plan.changes.iter().filter(replaces);
        let over: Vec<String> = over.map(|c| c.rel().to_owned()).collect();
        for folder in over {
            let is_folder = |c: &Change| matches!(c, Change::Add(e) if matches!(e.kind, Kind::Dir));
            if !self
                .chosen()
                .any(|c| holds(&folder, c.rel()) && !is_folder(c))
            {
                self.unticked.insert(folder);
            }
        }
    }

    /// Unticks every line.
    pub fn untick_all(&mut self) {
        let lines = self.plan.changes.iter().map(|c| line_of(c.rel()));
        self.unticked = lines.map(String::from).collect();
    }

    /// Ticks the line at `rel` with everything in it. A file can't go
    /// without the folder it is in, so an unticked one over it is ticked
    /// too, and the rest of what is in that folder stays out line by line.
    pub fn tick(&mut self, rel: &str) {
        self.unticked.remove(rel);
        let inside = format!("{rel}/");
        let under = self.unticked.range(inside.clone()..);
        let under: Vec<String> = under
            .take_while(|p| p.starts_with(&inside))
            .cloned()
            .collect();
        for path in under {
            self.unticked.remove(&path);
        }
        // The outermost first: what it puts in its place is looked at next.
        let over: Vec<&str> = rel.match_indices('/').map(|(i, _)| &rel[..i]).collect();
        for folder in over {
            if !self.unticked.remove(folder) {
                continue;
            }
            let lines = self.plan.changes.iter().map(|c| line_of(c.rel()));
            let others =
                lines.filter(|l| holds(folder, l) && *l != rel && !holds(l, rel) && !holds(rel, l));
            self.unticked.extend(others.map(String::from));
        }
    }
}

/// The paths of a project that a program asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct Paths {
    /// The name of the project's folder they are in. It can be left out
    /// where the project has one, or where each path begins with its name.
    pub folder: Option<String>,
    /// Each a file, or a folder for all that is in it.
    pub paths: Vec<String>,
}

/// Paths a program asked for that no transfer can go by, in words for it.
#[derive(Debug)]
pub struct Unfit(pub String);

impl std::fmt::Display for Unfit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Unfit {}

/// Which of `wanted` are `rel` or a folder it is in.
fn asked_for<'a>(wanted: &BTreeSet<&'a str>, rel: &str) -> Vec<&'a str> {
    let paths = above(rel).chain([rel]);
    paths.filter_map(|p| wanted.get(p).copied()).collect()
}

/// `path` as it is inside the folder called `name`, where it begins with
/// that name, as a compare lists it.
fn inside<'a>(name: &str, path: &'a str) -> Option<&'a str> {
    let rest = path.strip_prefix(name)?.strip_prefix('/')?;
    (!rest.is_empty()).then_some(rest)
}

/// Whether anything that differs is at `rel` in `f`, or in it.
fn differs(f: &FolderPreview, rel: &str) -> bool {
    let at = |path: &str| path == rel || holds(rel, path);
    f.plan.changes.iter().any(|c| at(c.rel())) || f.skipped.iter().any(|(path, _)| at(path))
}

/// Which of the folders in `p` the paths of `asked` are in, or None where
/// each path says it itself.
fn folder_of(p: &Preview, asked: &Paths) -> Result<Option<usize>, Unfit> {
    let names: Vec<&str> = p.folders.iter().map(|f| f.name.as_str()).collect();
    let left_out = |name: &str| {
        let why = p.left_out.iter().find(|l| l.name == name)?;
        let why = format!("The folder `{name}` can't be transferred: {}", why.reason);
        Some(Unfit(why))
    };
    if let Some(name) = &asked.folder {
        let at = names.iter().position(|n| n == name);
        let none = || Unfit(format!("The project has no folder `{name}` to transfer."));
        return at
            .map(Some)
            .ok_or_else(|| left_out(name).unwrap_or_else(none));
    }
    if names.len() + p.left_out.len() <= 1 {
        let why = p.left_out.first().map(|l| l.reason.as_str());
        let none = || Unfit(why.unwrap_or("The project has no folder.").into());
        return names.first().map(|_| Some(0)).ok_or_else(none);
    }
    let says = |path: &&String| names.iter().any(|n| inside(n, path).is_some());
    let Some(odd) = asked.paths.iter().find(|path| !says(path)) else {
        return Ok(None);
    };
    let mut gone = p.left_out.iter().map(|l| l.name.as_str());
    if let Some(why) = gone.find(|n| inside(n, odd).is_some()).and_then(left_out) {
        return Err(why);
    }
    let all: Vec<String> = names.iter().map(|n| format!("`{n}`")).collect();
    Err(Unfit(format!(
        "The project has more than one folder, so say which one \"files\" are in with \
         \"folder\": {}. Or begin each path with its folder's name, as a compare lists them.",
        all.join(", ")
    )))
}

/// Leaves only the changes at `asked` ticked in `p`, with the folders they
/// need, and removes nothing by a line of its own: a path that the sending
/// computer doesn't have is more likely a slip than a wish to delete it.
/// Returns the paths that bring no change, but for those that are skipped.
pub fn choose(p: &mut Preview, asked: &Paths) -> Result<Vec<String>, Unfit> {
    let at = folder_of(p, asked)?;
    let mut idle: BTreeSet<String> = BTreeSet::new();
    for (i, f) in p.folders.iter_mut().enumerate() {
        // Each path as it is in this folder, with how it was given. One can
        // go by a compare's list also where the folder needs no name, but
        // for what is really there under it.
        let here = |path: &'_ String| -> Option<(String, String)> {
            let rest = inside(&f.name, path);
            let rel = match at {
                None => rest?,
                Some(at) if at == i => rest
                    .filter(|rest| !differs(f, path) && differs(f, rest))
                    .unwrap_or(path),
                Some(_) => return None,
            };
            Some((rel.to_owned(), path.clone()))
        };
        let given: Vec<(String, String)> = asked.paths.iter().filter_map(here).collect();
        let wanted: BTreeSet<&str> = given.iter().map(|(rel, _)| rel.as_str()).collect();
        let gives = |c: &Change| !matches!(c, Change::RemoveFile(_) | Change::RemoveDir { .. });
        let mut met = BTreeSet::new();
        // The folders over what is taken, which it can't go without.
        let mut over = BTreeSet::new();
        for c in f.plan.changes.iter().filter(|c| gives(c)) {
            let hits = asked_for(&wanted, c.rel());
            if !hits.is_empty() {
                met.extend(hits);
                over.extend(above(c.rel()));
            }
        }
        // What is skipped is told as that, with why.
        let skipped = f.skipped.iter();
        met.extend(skipped.flat_map(|(rel, _)| asked_for(&wanted, rel)));
        let taken = |c: &Change| {
            gives(c) && (over.contains(c.rel()) || under_any(c.rel(), |p| wanted.contains(p)))
        };
        let left = f.plan.changes.iter().filter(|c| !taken(c));
        f.unticked = left.map(|c| c.rel().to_owned()).collect();
        if !given.is_empty() {
            let blocked = f.replaced.iter().find(|r| {
                let writer = f.writer_of(r);
                writer.is_some_and(|w| !f.is_unticked(w))
            });
            let mut kinds = f.chosen().filter(|c| matches!(c, Change::Replace { .. }));
            let in_the_way = blocked.map(|r| r.rel.as_str());
            if let Some(rel) = in_the_way.or_else(|| kinds.next().map(Change::rel)) {
                return Err(Unfit(format!(
                    "`{rel}` is of one kind on one computer and of another on the other, such as \
                     a file and a folder. A transfer with \"files\" removes nothing, so it can't \
                     take its place. Leave out what needs it, or transfer the whole project."
                )));
            }
            let same = given.iter().filter(|(rel, _)| !met.contains(rel.as_str()));
            idle.extend(same.map(|(_, path)| path.clone()));
        }
    }
    Ok(idle.into_iter().collect())
}

#[cfg(test)]
#[path = "chosen_tests.rs"]
mod tests;
