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

/// The paths of one of a project's folders that a program asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct Paths {
    /// The folder's name. It can be left out where the project has one.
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

/// Leaves only the changes at `asked` ticked in `p`, with the folders they
/// need, and removes nothing by a line of its own: a path that the sending
/// computer doesn't have is more likely a slip than a wish to delete it.
/// Returns the paths that bring no change, but for those that are skipped.
pub fn choose(p: &mut Preview, asked: &Paths) -> Result<Vec<String>, Unfit> {
    let names: Vec<&str> = p.folders.iter().map(|f| f.name.as_str()).collect();
    let at = match &asked.folder {
        Some(name) => names.iter().position(|n| n == name).ok_or_else(|| {
            let why = p.left_out.iter().find(|l| l.name == *name);
            Unfit(match why {
                Some(l) => format!("The folder `{name}` can't be transferred: {}", l.reason),
                None => format!("The project has no folder `{name}` to transfer."),
            })
        })?,
        None if names.len() + p.left_out.len() > 1 => {
            let all = names.iter().map(|n| format!("`{n}`"));
            let all: Vec<String> = all.collect();
            return Err(Unfit(format!(
                "The project has more than one folder, so say which one \"files\" are in with \
                 \"folder\": {}.",
                all.join(", ")
            )));
        }
        None if names.is_empty() => {
            let why = p.left_out.first().map(|l| l.reason.as_str());
            return Err(Unfit(why.unwrap_or("The project has no folder.").into()));
        }
        None => 0,
    };
    let mut idle: Vec<String> = Vec::new();
    for (i, f) in p.folders.iter_mut().enumerate() {
        let wanted: BTreeSet<&str> = match i == at {
            true => asked.paths.iter().map(String::as_str).collect(),
            false => BTreeSet::new(),
        };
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
        if i == at {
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
            let same = wanted.iter().filter(|p| !met.contains(*p));
            idle.extend(same.map(|p| p.to_string()));
        }
    }
    Ok(idle)
}

#[cfg(test)]
#[path = "chosen_tests.rs"]
mod tests;
