//! Destination entries that writing the source removes without a removal
//! line of their own, which the preview warns about, and the ones that
//! need such a line where a folder only changed the case of its name.

use super::preview::Replaced;
use crate::ignore_rules::Matcher;
use crate::manifest::{Change, Entry, Kind, Manifest, Plan};
use std::collections::{HashMap, HashSet};

/// What takes a replaced entry's place, as the warning names it.
pub(super) fn by(kind: &Kind) -> String {
    match kind {
        Kind::Dir => "a folder",
        Kind::Symlink { .. } => "a link",
        Kind::File { .. } => "a file",
    }
    .into()
}

/// Everything under the destination folder `rel`, ignored files included.
pub(super) fn folder_replaced(rel: &str, dst: &Manifest, by: String) -> Replaced {
    let prefix = format!("{rel}/");
    let tracked = dst
        .entries
        .iter()
        .filter(|e| e.rel.starts_with(&prefix) && e.kind != Kind::Dir)
        .count() as u64;
    let ignored = dst.ignored_in_dir.get(rel).copied().unwrap_or(0);
    Replaced {
        rel: rel.to_string(),
        files: tracked + ignored,
        ignored,
        by,
        was_folder: true,
    }
}

/// The folders above `rel`, the nearest first.
pub(super) fn above(rel: &str) -> impl Iterator<Item = &str> {
    rel.rmatch_indices('/').map(|(i, _)| &rel[..i])
}

/// `rel` as the destination spells it once the folders above it have
/// taken the source's spelling.
fn respelled(rel: &str, src_lower: &HashMap<String, &Entry>) -> String {
    let renamed = above(rel).find_map(|a| {
        let theirs = src_lower.get(&a.to_lowercase())?;
        Some(format!("{}{}", theirs.rel, &rel[a.len()..]))
    });
    renamed.unwrap_or_else(|| rel.to_string())
}

/// The removals for what is under the destination folder `rel` and under
/// no spelling in the source, whose paths `src_lower` has in lower case: a
/// folder renamed only in case keeps what is in it on a disk that ignores
/// case, so removing the old spelling would not do. A folder that goes
/// stands for all it holds, and the deepest of them come first.
///
/// An entry the source has as another kind of thing gets a line too, for
/// the caller to tell as replaced: writing the source's removes it. What
/// `ignore` leaves out under the spelling it is about to get stays, as
/// no later scan would list it for anyone to miss.
pub(super) fn gone_within(
    rel: &str,
    dst: &Manifest,
    src_lower: &HashMap<String, &Entry>,
    ignore: &Matcher,
) -> Vec<Change> {
    // A scan sorts by path: what is under `rel` lies together, and a
    // folder comes before what it holds.
    let under = format!("{rel}/");
    let from = dst.entries.partition_point(|e| e.rel < under);
    let inside = dst.entries[from..]
        .iter()
        .take_while(|e| e.rel.starts_with(&under));
    let mut tops: Vec<&Entry> = Vec::new();
    // Each folder that goes, with the files in it.
    let mut files: HashMap<&str, u64> = HashMap::new();
    let mut left_out = HashMap::new();
    for e in inside {
        if let Some(top) = above(&e.rel).find(|a| files.contains_key(a)) {
            if let (Kind::File { .. }, Some(n)) = (&e.kind, files.get_mut(top)) {
                *n += 1;
            }
            continue;
        }
        let is_dir = e.kind == Kind::Dir;
        match src_lower.get(&e.rel.to_lowercase()) {
            // It stays, under the source's spelling.
            Some(theirs) if (theirs.kind == Kind::Dir) == is_dir => continue,
            Some(_) => {}
            None => {
                let soon = respelled(&e.rel, src_lower);
                if ignore.leaves_out_with(&soon, is_dir, &mut left_out) {
                    continue;
                }
            }
        }
        if is_dir {
            files.insert(&e.rel, 0);
        }
        tops.push(e);
    }
    let depth = |e: &Entry| e.rel.matches('/').count();
    tops.sort_by(|a, b| depth(b).cmp(&depth(a)).then(a.rel.cmp(&b.rel)));
    let removal = |e: &Entry| match e.kind {
        Kind::Dir => Change::RemoveDir {
            rel: e.rel.clone(),
            files: files.get(e.rel.as_str()).copied().unwrap_or(0),
            ignored: dst.ignored_in_dir.get(&e.rel).copied().unwrap_or(0),
        },
        _ => Change::RemoveFile(e.rel.clone()),
    };
    tops.into_iter().map(removal).collect()
}

/// Destination folders a `Replace` turns into a file or link, which removes
/// everything inside them without a removal line of their own.
pub fn replaced_folders(plan: &Plan, dst: &Manifest) -> Vec<Replaced> {
    let dst_dirs: HashSet<&str> = dst
        .entries
        .iter()
        .filter(|e| e.kind == Kind::Dir)
        .map(|e| e.rel.as_str())
        .collect();
    plan.changes
        .iter()
        .filter_map(|c| match c {
            Change::Replace { entry }
                if entry.kind != Kind::Dir && dst_dirs.contains(entry.rel.as_str()) =>
            {
                Some(folder_replaced(&entry.rel, dst, by(&entry.kind)))
            }
            _ => None,
        })
        .filter(|r| r.files > 0)
        .collect()
}
