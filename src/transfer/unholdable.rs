//! Names one computer's disk can't hold, and what a plan does about them.

use super::clashes;
use super::preview::Replaced;
use super::replaced::{above, by, folder_replaced, gone_within};
use super::respelled::{New, Renamed, note};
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

/// Why a disk of `os` can't hold `e`, whatever else is on it.
pub(super) fn own_reason(e: &Entry, os: Os) -> Option<String> {
    if e.rel.contains('\\') {
        return Some(
            "Its name contains a backslash, which Windows reads as a folder separator.".into(),
        );
    }
    match os {
        Os::Windows => windows_reason(&e.rel, &e.kind),
        Os::MacOs | Os::Linux => None,
    }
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
    /// Destination entries that writing another kind of thing removes, under
    /// a name that the disk there takes for theirs.
    pub replaced: Vec<Replaced>,
    /// See `FolderPreview::renamed`.
    pub renamed: Renamed,
}

/// Takes out of `plan` what the destination can't hold: names with a
/// backslash always, names Windows forbids and symlinks when it is Windows,
/// all but one of the names its disk takes for one (`clashes::behind`),
/// files under the name of an ignored folder there (`clashes::ignored`), and
/// names that aren't valid UTF-8, which can't travel.
///
/// Some removals are left in place: names with a backslash, which can't be
/// addressed safely, and names the source's own disk can't hold, which it
/// never has: those Windows forbids, and others `clashes::beside` tells.
///
/// A removal of what the plan writes over is no line of its own: the disk
/// there takes the two names for one (`respelled::New`), so left out or gone
/// wrong on their own, the two would cost the only copy. For a folder, what
/// the source no longer has in it is removed instead, but for what `ignore`
/// leaves out under the folder's new spelling. When the two differ in kind
/// (file against folder), writing the source still removes the destination
/// entry, so it is returned as `Replaced` for the preview to show.
pub fn drop_unholdable(
    plan: Plan,
    src: &Manifest,
    dst: &Manifest,
    src_os: Os,
    dest_os: Os,
    ignore: &Matcher,
) -> Holdable {
    let behind = clashes::behind(src, dst, dest_os);
    let beside = clashes::beside(src, dst, src_os);
    let ignored = clashes::ignored(dst, dest_os);
    let stays_behind = |rel: &str| {
        let mut all = above(rel).chain([rel]);
        !behind.is_empty() && all.any(|r| behind.contains_key(r))
    };
    let new = New::of(src, dst, dest_os, |rel| !stays_behind(rel));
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
    let (mut replaced, mut renamed) = (Vec::new(), Renamed::new());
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
            if let Some(why) = beside.get(rel.as_str()) {
                left_in_place.push((rel.clone(), why.clone()));
                continue;
            }
            match new.over(rel) {
                None => kept.push(change),
                // Skipped, it takes nothing's place.
                Some(s) if own_reason(s, dest_os).is_some() => {}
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
                Some(s) if is_dir => {
                    note(&mut renamed, s, rel);
                    let gone = gone_within(rel, dst, &new, ignore, &mut renamed);
                    gone.into_iter().rev().for_each(|c| changes.push_front(c));
                }
                Some(s) => note(&mut renamed, s, rel),
            }
            continue;
        };
        let rel = entry.rel.clone();
        let reason = if let Some(top) = skipped_tops.iter().find(|t| within(&rel, t)) {
            Some(format!("It is inside `{top}`, which was skipped."))
        } else {
            own_reason(entry, dest_os)
                .or_else(|| behind.get(rel.as_str()).cloned())
                .or_else(|| ignored(entry))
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
        renamed,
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

#[cfg(test)]
#[path = "unholdable_case_tests.rs"]
mod case_tests;
#[cfg(test)]
#[path = "clashes_random_tests.rs"]
mod clash_random_tests;
#[cfg(test)]
#[path = "clashes_tests.rs"]
mod clash_tests;
#[cfg(test)]
#[path = "unholdable_random_tests.rs"]
mod random_tests;
#[cfg(test)]
#[path = "respelled_tests.rs"]
mod respelled_tests;
#[cfg(test)]
#[path = "unholdable_tests.rs"]
mod tests;
