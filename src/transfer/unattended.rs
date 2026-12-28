//! A transfer nobody looks over before it runs, as a program asks for one
//! through the control API. It is the whole transfer: every line is
//! ticked, also the ones a preview unticks itself for a person to decide
//! about. What it took that only the receiving computer had is told
//! afterwards instead.

use super::Failed;
use super::prepare::prepare_with;
use super::preview::{Preview, TransferRequest};
use super::theirs::Stage;
use crate::manifest::Change;
use crate::net::{Connection, Shared};
use std::collections::HashMap;
use std::collections::hash_map::Entry;

/// A path the transfer replaces or removes on the receiving computer
/// although nothing shows that the other computer ever had what is
/// there (`FolderPreview::unproven`): changed or made there since the last
/// transfer, or there before the first.
#[derive(Clone, Debug, PartialEq)]
pub struct OnlyHere {
    /// The folder's name.
    pub folder: String,
    /// What was there. A folder that goes for a name of another case, on a
    /// disk that holds one of the two, is told by its own name.
    pub rel: String,
    /// The path of the plan's line that takes it, which a failure names.
    pub line: String,
    /// What was there was a folder.
    pub is_dir: bool,
    /// Removed, as the sending computer doesn't have it, rather than
    /// replaced by that computer's copy.
    pub removed: bool,
    /// The folder could not be removed whole, and some of what was in it
    /// may be gone. Only `taken` knows, once the transfer has run.
    pub in_part: bool,
}

/// The preview of a pull nobody will look over. A folder new to this
/// computer goes under its Projects folder: where the other computer
/// keeps it is that computer's word, and under home it could name a
/// folder this computer's programs start from. `told` hears whether
/// someone there has to approve it.
pub async fn prepare_unseen(
    conn: &mut Connection,
    shared: &Shared,
    req: TransferRequest,
    told: impl Fn(Stage),
) -> anyhow::Result<Preview> {
    prepare_with(conn, shared, req, Default::default(), false, told).await
}

/// Ticks every line of `p`, so that running it leaves the receiving
/// computer's copy like the sending one's. Returns the lines that take
/// what only the receiving computer had, for `taken` once it has run.
pub fn whole(p: &mut Preview) -> Vec<OnlyHere> {
    for f in &mut p.folders {
        f.unticked.clear();
    }
    only_here(p)
}

/// The ticked lines of `p` that take what only the receiving computer had.
pub fn only_here(p: &Preview) -> Vec<OnlyHere> {
    let mut all = Vec::new();
    for f in &p.folders {
        // Each folder that goes for what a line writes, by that line's
        // path: its own or, on a disk that ignores case, another
        // spelling of it.
        let folders = f.replaced.iter().filter(|r| r.was_folder);
        let folders: HashMap<&str, &str> = folders
            .filter_map(|r| Some((f.writer_of(r)?, r.rel.as_str())))
            .collect();
        let unproven = |c: &&Change| f.unproven.contains(c.rel());
        for c in f.chosen().filter(unproven) {
            let line = c.rel();
            let (rel, is_dir) = match c {
                Change::RemoveDir { .. } => (line, true),
                Change::Add(_) | Change::Replace { .. } => match folders.get(line) {
                    Some(was) => (*was, true),
                    None => (line, false),
                },
                _ => (line, false),
            };
            all.push(OnlyHere {
                folder: f.name.clone(),
                rel: rel.to_string(),
                line: line.to_string(),
                is_dir,
                removed: matches!(c, Change::RemoveFile(_) | Change::RemoveDir { .. }),
                in_part: false,
            });
        }
    }
    all
}

/// What a transfer whose lines `failed` took of `all`, the lines `whole`
/// returned. A line that failed left its path as it was, except one that
/// failed while a folder here was going: removing one goes file by file,
/// so some of what was in it may be gone, and it is told as that. A
/// repository's own files change with every commit and only make sense
/// together, so one line stands for all of them.
pub fn taken(all: &[OnlyHere], failed: &Failed) -> Vec<OnlyHere> {
    let mut repositories: HashMap<(&str, &str), usize> = HashMap::new();
    let mut told: Vec<OnlyHere> = Vec::new();
    for o in all {
        let in_part = match failed.at(&o.folder, &o.line) {
            None => false,
            Some(_) if failed.part_gone(&o.folder, &o.line) => true,
            // Told as left: a file is written aside and renamed in, and
            // the other computer refuses before anything here is touched.
            Some(_) => continue,
        };
        let Some(git) = repository(&o.rel) else {
            told.push(OnlyHere {
                in_part,
                ..o.clone()
            });
            continue;
        };
        match repositories.entry((&o.folder, git)) {
            // One of its lines that took something for sure says more
            // than another that may have.
            Entry::Occupied(at) => told[*at.get()].in_part &= in_part,
            Entry::Vacant(at) => {
                at.insert(told.len());
                told.push(OnlyHere {
                    rel: git.to_string(),
                    is_dir: true,
                    // Only the repository's own folder going is its removal.
                    removed: o.removed && git == o.rel,
                    in_part,
                    ..o.clone()
                });
            }
        }
    }
    told
}

/// The repository's own folder that `rel` is or is in: up to its `.git`.
fn repository(rel: &str) -> Option<&str> {
    let mut end = 0;
    for part in rel.split('/') {
        end += part.len();
        if part == ".git" {
            return Some(&rel[..end]);
        }
        end += 1;
    }
    None
}

#[cfg(test)]
#[path = "unattended_part_tests.rs"]
mod part_tests;
#[cfg(test)]
#[path = "unattended_tests.rs"]
mod tests;
