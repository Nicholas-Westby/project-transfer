//! Files that a note is given by their place on this computer. One that came
//! with another note, or an earlier version of this one, is gone from the
//! disk once nothing keeps it, so whatever names it now has to.

use super::{Attached, Kept};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The files that notes here have.
pub struct Known<'a> {
    at: HashMap<&'a Path, &'a Attached>,
    /// The folders of the notes that came with files, as the disk has them.
    kept: Vec<(PathBuf, &'a Arc<Kept>)>,
}

impl<'a> Known<'a> {
    /// `own` are those that the note has now, and `all` those of every note
    /// here and of what each held before.
    pub fn of(own: &'a [Attached], all: impl IntoIterator<Item = &'a Attached>) -> Known<'a> {
        let mut kept: HashMap<&Path, &Arc<Kept>> = HashMap::new();
        let mut at = HashMap::new();
        for a in all {
            // One of this computer's own may have changed since.
            if let Some(k) = &a.kept {
                at.insert(a.path.as_path(), a);
                kept.insert(&k.path, k);
            }
        }
        at.extend(own.iter().map(|a| (a.path.as_path(), a)));
        let kept = kept.into_iter().map(|(at, k)| (real(at), k)).collect();
        Known { at, kept }
    }

    /// The file or folder at `path`, or why no note can have it.
    pub fn look(&self, path: &Path) -> Result<Attached, String> {
        if let Some(a) = self.at.get(path) {
            return Ok((*a).clone());
        }
        let mut found = Attached::look(path)?;
        if !self.kept.is_empty() {
            let real = real(path);
            let kept = self.kept.iter().find(|(at, _)| real.starts_with(at));
            found.kept = kept.map(|(_, k)| Arc::clone(k));
        }
        Ok(found)
    }
}

/// `path` as the disk has it, whatever link leads there.
fn real(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

#[cfg(test)]
#[path = "known_tests.rs"]
mod tests;
