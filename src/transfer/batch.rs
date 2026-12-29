//! A batch: several projects with one computer, compared one after another
//! and run after one confirmation, and the check that keeps its projects
//! out of each other's way.

use super::preview::Preview;
use crate::model::{Direction, InstanceId, ProjectId, TransferKind};
use crate::plain::fold;

#[derive(Clone, Debug, PartialEq)]
pub struct BatchRequest {
    pub peer: InstanceId,
    /// What each project does; a sync picks each one's way by itself.
    pub kind: TransferKind,
    /// In the order they are compared and run.
    pub projects: Vec<ProjectId>,
    pub send_everything: bool,
}

/// For each preview, why it can't run in the same batch as one before it,
/// or None when it can. Each was compared before any of them ran, so two
/// projects new to a computer can both plan a folder in the same place,
/// neither aware of the other: the later one is left out.
/// `previews` holds each project's name and its preview, if it has one.
pub fn clashes(previews: &[(&str, Option<&Preview>)]) -> Vec<Option<String>> {
    let mut kept: Vec<(&str, &Preview)> = Vec::new();
    let mut out = Vec::with_capacity(previews.len());
    for &(name, preview) in previews {
        let why = preview.and_then(|p| kept.iter().find_map(|&(other, q)| clash(p, q, other)));
        if let (Some(p), None) = (preview, &why) {
            kept.push((name, p));
        }
        out.push(why);
    }
    out
}

/// Why `p` can't run after `q`, the preview of `other`.
fn clash(p: &Preview, q: &Preview, other: &str) -> Option<String> {
    if p.request.project == q.request.project {
        return Some(format!(
            "It is the same project as {other}, which is already in this batch."
        ));
    }
    // A push writes on the other computer and a pull here; only folders on
    // the same computer can collide.
    if p.request.direction != q.request.direction {
        return None;
    }
    let mine = p.folders.iter().find(|f| {
        q.folders
            .iter()
            .any(|g| overlap(&f.dest_path, &g.dest_path))
    })?;
    let place = match p.request.direction {
        Direction::Push => "on the other computer",
        Direction::Pull => "here",
    };
    Some(format!(
        "Its folder {} would go to `{}` {place}, where {other} goes too. Transfer it on its own \
         once this batch is done.",
        mine.name, mine.dest_path
    ))
}

/// Whether two folders are the same or one holds the other. Case and what
/// else a Mac makes nothing of is set aside, whichever computers these are:
/// leaving a project out by mistake costs a second transfer, not files.
fn overlap(a: &str, b: &str) -> bool {
    let (a, b) = (normal(a), normal(b));
    let inside = |outer: &str, inner: &str| {
        inner
            .strip_prefix(outer)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/') || outer.ends_with('/'))
    };
    inside(&a, &b) || inside(&b, &a)
}

/// One spelling for comparing paths from any system.
fn normal(path: &str) -> String {
    let unified = fold(&path.replace('\\', "/"));
    match unified.trim_end_matches('/') {
        // A root such as `/` keeps its slash.
        "" => unified,
        trimmed => trimmed.to_string(),
    }
}

#[cfg(test)]
#[path = "batch_tests.rs"]
mod tests;
