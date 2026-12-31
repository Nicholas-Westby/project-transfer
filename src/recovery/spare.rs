//! A continuous push or pull replaces a file each time it is saved, many
//! times an hour, and a version kept of each would push everything else out
//! of the history. Of one that such a transfer wrote itself, a version is
//! kept only every so often. Whatever else is there is always kept.

use crate::manifest::{Kind, Manifest, mtime_ms};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long the last kept version of a file stands for the ones after it.
const EVERY: Duration = Duration::from_secs(10 * 60);

/// What one continuous push or pull did so far, over all of its passes.
#[derive(Default)]
pub(crate) struct Spare(Mutex<HashMap<PathBuf, Done>>);

/// Size and time of a file as the disk has them.
pub(crate) type Stamp = (u64, i64);

#[derive(Default)]
struct Done {
    /// When a version of the file was kept last, as it was replaced and as
    /// it was removed.
    kept: [Option<Instant>; 2],
    /// What a pass wrote there last.
    wrote: Option<Stamp>,
    /// The time it was to have, where the disk keeps another: one with FAT
    /// rounds it.
    sent_ms: Option<i64>,
}

impl Spare {
    fn lock(&self) -> MutexGuard<'_, HashMap<PathBuf, Done>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether what is at `path` needs no version of its own as it is
    /// replaced or `removed`: a pass wrote it, and one was kept a moment ago
    /// as the same happened to it. Some programs save by taking the old file
    /// away first.
    pub(super) fn covers(&self, path: &Path, removed: bool, now: Instant) -> bool {
        let all = self.lock();
        let Some(done) = all.get(path) else {
            return false;
        };
        let kept = done.kept[usize::from(removed)];
        let lately = kept.is_some_and(|at| now.duration_since(at) < EVERY);
        lately && done.wrote.is_some() && done.wrote == stamp(path)
    }

    /// Whether what is at `path` is just what a pass put there.
    pub(crate) fn left_it(&self, path: &Path) -> bool {
        let wrote = self.lock().get(path).and_then(|d| d.wrote);
        wrote.is_some() && wrote == stamp(path)
    }

    pub(super) fn kept(&self, path: &Path, removed: bool, now: Instant) {
        let mut all = self.lock();
        let done = all.entry(path.to_owned()).or_default();
        done.kept[usize::from(removed)] = Some(now);
    }

    /// Notes what a pass just put in place at `path`, which was to have this
    /// time. The `stamp` is from before it had its name: from then on its
    /// user can save it, and that would pass for what the pass wrote.
    pub(super) fn wrote(&self, path: &Path, stamp: Option<Stamp>, mtime_ms: i64) {
        let mut all = self.lock();
        let done = all.entry(path.to_owned()).or_default();
        done.wrote = stamp;
        // The usual disk has the time to the letter.
        let other = stamp.filter(|(_, at)| *at != mtime_ms);
        done.sent_ms = other.map(|_| mtime_ms);
    }

    /// Gives files in `m`, a scan of `root`, the time that a pass sent them
    /// with, while they are as it left them. By the disk's own, each would
    /// pass for one that was changed here since, where the answer that told
    /// of that one never came. It goes beside, for the record of what both
    /// hold.
    pub(crate) fn times_as_sent(&self, root: &Path, m: &mut Manifest) {
        for (path, done) in self.lock().iter() {
            let (Some(wrote), Some(sent)) = (done.wrote, done.sent_ms) else {
                continue;
            };
            let Ok(rel) = path.strip_prefix(root) else {
                continue;
            };
            let rel = rel.to_string_lossy();
            let rel = rel.replace(std::path::MAIN_SEPARATOR, "/");
            let at = m.entries.binary_search_by(|e| e.rel.as_str().cmp(&rel));
            if let Ok(i) = at
                && let Kind::File { size, mtime_ms, .. } = &mut m.entries[i].kind
                && (*size, *mtime_ms) == wrote
            {
                m.own_times.insert(rel, *mtime_ms);
                *mtime_ms = sent;
            }
        }
    }
}

/// The disk can round the time that a file was given.
pub(crate) fn stamp(path: &Path) -> Option<Stamp> {
    let m = path.symlink_metadata().ok().filter(|m| m.is_file())?;
    Some((m.len(), mtime_ms(&m)))
}
