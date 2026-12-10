//! What a transfer wrote or made, by what the disk calls each entry.
//! Another spelling of a name (case, or composed against decomposed letters
//! on a Mac) can reach the same file, and removing that spelling must not
//! delete what was just written.

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

/// What the disk calls a file or folder, whatever spelling reached it.
#[cfg(unix)]
fn identity(m: &std::fs::Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    Some((m.dev(), m.ino()))
}

/// Windows tells spellings apart except by case, and the preview already
/// keeps back removals that differ only by case.
#[cfg(not(unix))]
fn identity(_: &std::fs::Metadata) -> Option<(u64, u64)> {
    None
}

/// Looks at the entry itself and never at what a link points to, since a
/// removal takes the link away, not its target.
fn identity_at(path: &Path) -> Option<(u64, u64)> {
    identity(&std::fs::symlink_metadata(path).ok()?)
}

/// Shared by an `Applier` and the files it is receiving.
#[derive(Clone, Default)]
pub(super) struct Written(Arc<Mutex<HashSet<(u64, u64)>>>);

impl Written {
    /// A lock poisoned by a panic elsewhere must not stop a removal.
    fn lock(&self) -> MutexGuard<'_, HashSet<(u64, u64)>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Notes what is at `path` as written, once it is in place.
    pub(super) fn note(&self, path: &Path) {
        if let Some(id) = identity_at(path) {
            self.lock().insert(id);
        }
    }

    /// Whether this transfer wrote what is at `path`, under any spelling.
    pub(super) fn holds(&self, path: &Path) -> bool {
        identity_at(path).is_some_and(|id| self.lock().contains(&id))
    }
}
