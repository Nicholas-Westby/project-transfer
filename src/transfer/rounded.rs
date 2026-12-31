//! Files of which only the time differs, and by no more than a disk makes of
//! it that can't hold every one: FAT has a time for every other second, HFS+
//! for each second and exFAT for each hundredth of one. Set right, such a time
//! would be as it was once more, after every transfer.

use crate::manifest::{Change, Entry, Kind, Manifest, Plan};

const STEPS: [i64; 3] = [10, 1000, 2000];

/// Takes them out of `plan`, which writes into the folder that `dst` is the
/// scan of. Returns them as they are there, for the record of what both hold:
/// a later change of either copy is then known to be of that one alone.
pub(super) fn leave(plan: &mut Plan, dst: &Manifest) -> Manifest {
    let mut left = Manifest::default();
    plan.changes.retain(|c| {
        let near = match c {
            Change::TimestampOnly(e) => as_near(e, dst),
            _ => None,
        };
        left.entries.extend(near.cloned());
        near.is_none()
    });
    left
}

/// `e` as `dst` has it, where the two times are that near.
fn as_near<'a>(e: &Entry, dst: &'a Manifest) -> Option<&'a Entry> {
    let at = dst.entries.binary_search_by(|d| d.rel.cmp(&e.rel)).ok()?;
    let there = &dst.entries[at];
    let (Kind::File { mtime_ms: a, .. }, Kind::File { mtime_ms: b, .. }) = (&e.kind, &there.kind)
    else {
        return None;
    };
    is_near(*a, *b).then_some(there)
}

/// Whether one of two times can be what such a disk made of the other.
pub(super) fn is_near(a: i64, b: i64) -> bool {
    // Either copy can be the one on such a disk.
    let one = |step: i64| a % step == 0 || b % step == 0;
    let near = |step: i64| a.abs_diff(b) < step.unsigned_abs();
    STEPS.iter().any(|step| one(*step) && near(*step))
}

#[cfg(test)]
#[path = "rounded_tests.rs"]
pub(super) mod tests;
