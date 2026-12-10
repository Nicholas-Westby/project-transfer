//! Names one computer's disk can't hold, and what a plan does about them.

use super::preview::Replaced;
use super::replaced::{by, folder_replaced, gone_within};
use crate::ignore_rules::Matcher;
use crate::manifest::{Change, Entry, Kind, Manifest, Plan};
use crate::model::Os;
use std::collections::{HashMap, HashSet, VecDeque};

/// The path a change creates or rewrites; None for removals.
fn written(c: &Change) -> Option<&Entry> {
    match c {
        Change::Add(e) | Change::TimestampOnly(e) => Some(e),
        Change::Update { entry, .. } | Change::Replace { entry } => Some(entry),
        Change::RemoveFile(_) | Change::RemoveDir { .. } => None,
    }
}

fn windows_reason(rel: &str, kind: &Kind) -> Option<String> {
    use crate::naming::{NameProblem, windows_problem};
    for part in rel.split('/') {
        if let Some(p) = windows_problem(part) {
            return Some(match p {
                NameProblem::ReservedOnWindows => {
                    format!("`{part}` is a reserved name on Windows.")
                }
                NameProblem::BadCharOnWindows(c) => {
                    format!("`{part}` contains `{c}`, which Windows does not allow in names.")
                }
                NameProblem::TrailingDotOrSpace => {
                    format!("`{part}` ends with a dot or space, which Windows does not allow.")
                }
                NameProblem::CaseCollision(_) => continue,
            });
        }
    }
    matches!(kind, Kind::Symlink { .. }).then(|| {
        "Symbolic links are skipped on Windows, where creating them needs special rights.".into()
    })
}

/// Whether Windows allows every part of the path `rel` as a name.
pub(super) fn windows_holds(rel: &str) -> bool {
    rel.split('/')
        .all(|part| crate::naming::windows_problem(part).is_none())
}

/// Whether `rel` is `top` or lies inside it.
pub(super) fn within(rel: &str, top: &str) -> bool {
    rel == top || (rel.starts_with(top) && rel.as_bytes().get(top.len()) == Some(&b'/'))
}

/// A plan with what the destination can't hold taken out.
#[derive(Debug, PartialEq)]
pub struct Holdable {
    pub plan: Plan,
    /// (rel, reason) for names the destination can't hold, which are not
    /// copied.
    pub skipped: Vec<(String, String)>,
    /// (rel, reason) for destination names the plan would remove, which
    /// stay instead.
    pub left_in_place: Vec<(String, String)>,
    /// Destination entries that writing a path differing only by case
    /// removes on a case-insensitive disk.
    pub replaced: Vec<Replaced>,
}

/// Takes out of `plan` what the destination can't hold: names with a
/// backslash always, names Windows forbids and symlinks when it is Windows,
/// later paths differing only by case when its disks ignore case, and names
/// that aren't valid UTF-8, which can't travel.
///
/// Some removals are left in place: names with a backslash, which can't be
/// addressed safely, and names a copy on Windows can't hold, which it never
/// has. A removal differing only by case from a source path is kept back,
/// as on a case-insensitive disk it would delete what was just written; for
/// a folder, what the source no longer has in it is removed instead, but
/// for what `ignore` leaves out under the folder's new spelling.
/// When the two differ in kind (file against folder), writing the source
/// still removes the destination entry on such a disk, so it is returned
/// as `Replaced` for the preview to show. A Linux disk keeps such names
/// apart, so there the removal goes ahead, unless the source ignores case
/// and so could never hold every name the destination has.
pub fn drop_unholdable(
    plan: Plan,
    src: &Manifest,
    dst: &Manifest,
    src_os: Os,
    dest_os: Os,
    ignore: &Matcher,
) -> Holdable {
    let one_name_per_case = dest_os.ignores_case();
    let collisions: HashMap<String, String> = match one_name_per_case {
        true => crate::naming::case_collisions(src.entries.iter().map(|e| e.rel.as_str()))
            .into_iter()
            .map(|(kept, skipped)| (skipped, kept))
            .collect(),
        false => HashMap::new(),
    };
    let src_lower: HashMap<String, &Entry> = src
        .entries
        .iter()
        .map(|e| (e.rel.to_lowercase(), e))
        .collect();
    let mut spellings: HashMap<String, usize> = HashMap::new();
    for e in &dst.entries {
        *spellings.entry(e.rel.to_lowercase()).or_default() += 1;
    }
    // What each destination path is, which a removal from a copy on
    // Windows checks below.
    let dst_kinds: HashMap<&str, &Kind> = match src_os {
        Os::Windows => dst
            .entries
            .iter()
            .map(|e| (e.rel.as_str(), &e.kind))
            .collect(),
        Os::MacOs | Os::Linux => HashMap::new(),
    };
    let mut skipped: Vec<(String, String)> = Vec::new();
    let mut left_in_place: Vec<(String, String)> = Vec::new();
    let mut replaced = Vec::new();
    // Changes come parent first, so a skipped folder is seen before its contents.
    let mut skipped_tops: Vec<String> = Vec::new();
    let mut kept = Vec::with_capacity(plan.changes.len());
    let mut changes: VecDeque<Change> = plan.changes.into();
    while let Some(change) = changes.pop_front() {
        let Some(entry) = written(&change) else {
            let (rel, is_dir) = match &change {
                Change::RemoveFile(r) => (r, false),
                Change::RemoveDir { rel, .. } => (rel, true),
                _ => unreachable!("written() covers the rest"),
            };
            // Such a name can't be addressed safely (a backslash separates
            // on Windows), and failing would stop every later mirror.
            if rel.contains('\\') {
                left_in_place.push((
                    rel.clone(),
                    "Its name contains a backslash, so it is left in place. Remove it by hand \
                     if it should go."
                        .into(),
                ));
                continue;
            }
            // Windows can't hold such a name, so the copy there never has
            // one, and that says nothing about whether this one should go.
            if let Some(why) = dst_kinds
                .get(rel.as_str())
                .and_then(|k| windows_reason(rel, k))
            {
                left_in_place.push((
                    rel.clone(),
                    format!("{why} The copy on Windows can't have it, so it is left in place."),
                ));
                continue;
            }
            let lower = rel.to_lowercase();
            match src_lower.get(&lower) {
                None => kept.push(change),
                // Both names are separate files here. A source that ignores
                // case holds one at most, so it can't say this one should go
                // while the other stays; with no other, the name changed case.
                Some(s) if !one_name_per_case => match src_os.ignores_case() {
                    true if spellings.get(&lower).is_some_and(|n| *n > 1) => {
                        left_in_place.push((rel.clone(), case_reason(&s.rel, src_os)));
                    }
                    _ => kept.push(change),
                },
                Some(s) if (s.kind == Kind::Dir) != is_dir => {
                    let r = if is_dir {
                        folder_replaced(rel, dst, by(&s.kind))
                    } else {
                        Replaced {
                            rel: rel.clone(),
                            files: 1,
                            ignored: 0,
                            by: by(&s.kind),
                            was_folder: false,
                        }
                    };
                    // An empty folder going away removes nothing worth a warning.
                    if r.files > 0 {
                        replaced.push(r);
                    }
                }
                // The folder stays, under its new spelling. What the source
                // no longer has in it would have gone with the folder, so it
                // goes by lines of its own, each held to the rules above.
                Some(_) if is_dir => {
                    let gone = gone_within(rel, dst, &src_lower, ignore);
                    gone.into_iter().rev().for_each(|c| changes.push_front(c));
                }
                Some(_) => {}
            }
            continue;
        };
        let rel = entry.rel.clone();
        let reason = if let Some(top) = skipped_tops.iter().find(|t| within(&rel, t)) {
            Some(format!("It is inside `{top}`, which was skipped."))
        } else if rel.contains('\\') {
            Some("Its name contains a backslash, which Windows reads as a folder separator.".into())
        } else if let Some(other) = collisions.get(&rel) {
            Some(format!(
                "It differs only by case from `{other}`, which is copied instead."
            ))
        } else if dest_os == Os::Windows {
            windows_reason(&rel, &entry.kind)
        } else {
            None
        };
        match reason {
            Some(why) => {
                skipped_tops.push(rel.clone());
                skipped.push((rel, why));
            }
            None => kept.push(change),
        }
    }
    let needs_hash = plan
        .needs_hash
        .into_iter()
        .filter(|r| !skipped.iter().any(|(s, _)| s == r))
        .collect();
    skipped.extend(
        src.not_utf8
            .iter()
            .map(|rel| (rel.clone(), NOT_UTF8_SENT.into())),
    );
    left_in_place.extend(
        not_utf8_kept(dst, &kept)
            .into_iter()
            .map(|rel| (rel, NOT_UTF8_KEPT.into())),
    );
    Holdable {
        plan: Plan {
            changes: kept,
            needs_hash,
        },
        skipped,
        left_in_place,
        replaced,
    }
}

const NOT_UTF8_SENT: &str =
    "Its name isn't valid UTF-8, which can't be sent to another computer. Rename it to copy it.";

const NOT_UTF8_KEPT: &str = "Its name isn't valid UTF-8, so it can't be compared with the other \
                             copy and is left in place. Rename or remove it by hand.";

/// The destination's names that aren't valid UTF-8 and stay, which is all
/// but those inside a folder the plan removes or replaces.
fn not_utf8_kept(dst: &Manifest, kept: &[Change]) -> Vec<String> {
    let gone: HashSet<&str> = kept
        .iter()
        .filter_map(|c| match c {
            Change::RemoveDir { rel, .. } => Some(rel.as_str()),
            Change::Replace { entry } => Some(entry.rel.as_str()),
            _ => None,
        })
        .collect();
    let inside_gone = |rel: &str| {
        rel.match_indices('/')
            .any(|(i, _)| gone.contains(&rel[..i]))
    };
    dst.not_utf8
        .iter()
        .filter(|rel| !inside_gone(rel))
        .cloned()
        .collect()
}

/// Why a destination name differing only by case from the source's `name`
/// stays, when the source, on `src_os`, can't hold both.
fn case_reason(name: &str, src_os: Os) -> String {
    let copy = match src_os {
        Os::MacOs => "the Mac",
        Os::Windows => "Windows",
        Os::Linux => "Linux",
    };
    format!(
        "It differs only by case from `{name}`. The copy on {copy} can't hold both, so it is left \
         in place."
    )
}

#[cfg(test)]
#[path = "unholdable_case_tests.rs"]
mod case_tests;
#[cfg(test)]
#[path = "unholdable_random_tests.rs"]
mod random_tests;
#[cfg(test)]
#[path = "unholdable_tests.rs"]
mod tests;
