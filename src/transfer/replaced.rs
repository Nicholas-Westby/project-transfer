//! Destination entries that writing the source removes without a removal
//! line of their own, which the preview warns about.

use super::preview::Replaced;
use crate::manifest::{Change, Kind, Manifest, Plan};
use std::collections::HashSet;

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
