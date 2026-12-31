//! A bounded, local history of file contents. One self-contained file per
//! version keeps publishing and pruning independent of the number of files
//! already saved. Only the receiving computer controls this store.

mod capture;
mod disk;
mod place;
mod restore;
mod spare;

use crate::model::Project;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

pub(crate) use capture::{Capture, STOPPED};
pub(crate) use spare::{Spare, Stamp, stamp};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preferences {
    pub enabled: bool,
    pub limit_mb: u32,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: true,
            limit_mb: 2000,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Version {
    pub id: u64,
    pub project: String,
    pub root: PathBuf,
    pub rel: String,
    pub removed: bool,
    pub size: u64,
    pub saved_ms: i64,
    modified_ms: i64,
    executable: bool,
}

#[derive(Clone, Default, Debug)]
pub struct Listing {
    /// Newest first, shared across UI frames.
    pub versions: Vec<Arc<Version>>,
    pub used: u64,
    pub skipped: u64,
}

#[derive(Clone)]
pub struct History {
    dir: PathBuf,
    index: Arc<Mutex<Index>>,
}

#[derive(Default)]
struct Index {
    prefs: Preferences,
    // Oldest first. The charge includes the header, with a minimum for
    // tiny and empty files so they can't fill the disk unaccounted for.
    entries: VecDeque<(Arc<Version>, u64)>,
    used: u64,
    skipped: u64,
    loaded: bool,
    last: u64,
}

impl History {
    pub(crate) fn new(home: &Path) -> Self {
        Self {
            dir: home.join("recovery"),
            index: Default::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Index> {
        self.index.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn load(&self, index: &mut Index) -> io::Result<()> {
        if !index.loaded {
            let mut found = VecDeque::new();
            for path in disk::files(&self.dir)? {
                let (v, _) = disk::open(&path)?;
                if path != self.file(v.id) {
                    return Err(io::Error::other("An unexpected recovery file was found."));
                }
                let bytes = disk::charge(path.metadata()?.len());
                found.push_back((Arc::new(v), bytes));
            }
            found.make_contiguous().sort_unstable_by_key(|(v, _)| v.id);
            index.used = found.iter().map(|(_, n)| n).sum();
            index.last = found.back().map_or(0, |(v, _)| v.id);
            index.entries = found;
            index.loaded = true;
        }
        Ok(())
    }

    fn file(&self, id: u64) -> PathBuf {
        self.dir.join(format!("{id}.ptv"))
    }

    /// Reading an existing catalog can involve many small files. Apply the
    /// preference immediately but let the window open while it is indexed.
    pub(crate) fn start(&self, runtime: &tokio::runtime::Runtime, prefs: Preferences) {
        self.lock().prefs = prefs;
        if self.dir.exists() {
            let history = self.clone();
            runtime.spawn_blocking(move || {
                let mut index = history.lock();
                if let Err(e) = history
                    .load(&mut index)
                    .and_then(|()| history.prune(&mut index, 0))
                {
                    tracing::warn!("Could not open recovery history: {e}");
                }
            });
        }
    }

    pub fn configure(&self, prefs: Preferences) -> io::Result<()> {
        let mut index = self.lock();
        index.prefs = prefs;
        self.load(&mut index)?;
        self.prune(&mut index, 0)
    }

    fn prune(&self, index: &mut Index, incoming: u64) -> io::Result<()> {
        if index.used.saturating_add(incoming) > index.limit() {
            disk::directory(&self.dir, false)?;
        }
        while index.used.saturating_add(incoming) > index.limit() {
            let Some((old, charge)) = index.entries.front() else {
                break;
            };
            match fs::remove_file(self.file(old.id)) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
            index.used -= charge;
            index.entries.pop_front();
        }
        Ok(())
    }

    pub fn list(&self) -> io::Result<Listing> {
        let mut index = self.lock();
        self.load(&mut index)?;
        Ok(Listing {
            versions: index.entries.iter().rev().map(|(v, _)| v.clone()).collect(),
            used: index.used,
            skipped: index.skipped,
        })
    }

    /// Works even when a corrupt record prevented loading the list. Never
    /// recursively delete a path taken from an index or from a project.
    pub fn clear(&self) -> io::Result<()> {
        let mut index = self.lock();
        index.loaded = false;
        for file in disk::files(&self.dir)? {
            fs::remove_file(file)?;
        }
        index.entries.clear();
        index.used = 0;
        index.skipped = 0;
        index.loaded = true;
        Ok(())
    }

    pub(crate) fn capture(&self, root: &Path, project: &Project) -> Capture {
        Capture::new(self.clone(), root, &project.name)
    }
}

impl Index {
    fn limit(&self) -> u64 {
        u64::from(self.prefs.limit_mb) * 1_000_000
    }
}

#[cfg(test)]
mod tests;
