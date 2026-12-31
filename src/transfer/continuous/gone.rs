//! Whether a folder still holds what a pass goes by. Nobody looks a pass
//! over, and a drive that was unplugged reads like a folder whose user
//! removed everything in it. So does one that was put somewhere else by
//! mistake. A program that saves a file it had open can be the first to
//! write there again.

use super::super::baseline::Baseline;
use crate::manifest::{Entry, Kind, Manifest};
use std::collections::HashSet;

/// Which of its files are gone, so that a pass leaves the folder alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::transfer) enum Gone {
    /// All of them, on the computer they come from.
    All,
    /// More than half of them, there too.
    Most,
    /// All of them, on the computer they go to.
    There,
}

/// This many go without a word where the look before had them, whatever part
/// of the folder that is.
const AT_ONCE: usize = 50;

/// Whether more than half of the files in `to` would go, as `from` has them
/// no more although `both` held them. `first` says that no look saw this
/// folder whole in its place yet: then more than one is enough.
pub(super) fn mostly(from: &Manifest, to: &Manifest, both: &Baseline, first: bool) -> bool {
    let all = to.entries.iter().filter(|e| own(e)).count();
    let least = if first { 1 } else { AT_ONCE };
    let most = |gone: usize| gone > least && gone * 2 > all;
    // Both lists are in order.
    let mut there = from.entries.iter().peekable();
    let gone = to.entries.iter().filter(|e| {
        while there.next_if(|f| f.rel < e.rel).is_some() {}
        there.peek().is_none_or(|f| f.rel != e.rel)
    });
    let held = |e: &&Entry| {
        own(e) && stamp(e).is_some_and(|(size, mtime_ms)| both.holds(&e.rel, size, mtime_ms))
    };
    let gone: Vec<&Entry> = gone.filter(held).collect();
    if !most(gone.len()) {
        return false;
    }
    // A file that only moved keeps its name, or its time where it got
    // another name.
    let stamps: HashSet<_> = from.entries.iter().filter_map(stamp).collect();
    let names: HashSet<_> = from.entries.iter().filter_map(name).collect();
    let moved = |e: &Entry| {
        stamp(e).is_some_and(|s| stamps.contains(&s)) || name(e).is_some_and(|n| names.contains(&n))
    };
    most(gone.into_iter().filter(|e| !moved(e)).count())
}

fn stamp(e: &Entry) -> Option<(u64, i64)> {
    match e.kind {
        Kind::File { size, mtime_ms, .. } => Some((size, mtime_ms)),
        _ => None,
    }
}

fn name(e: &Entry) -> Option<(&str, u64)> {
    let last = e.rel.rsplit('/').next()?;
    stamp(e).map(|(size, _)| (last, size))
}

/// Whether `e` is a file of the project's own.
pub(super) fn own(e: &Entry) -> bool {
    matches!(e.kind, Kind::File { .. }) && !e.rel.split('/').any(|part| part == ".git")
}

#[cfg(test)]
#[path = "gone_tests.rs"]
mod tests;
