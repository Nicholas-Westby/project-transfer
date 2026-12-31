use super::spare::{Stamp, stamp};
use super::{History, Spare, Version, disk};
use crate::ignore_rules::TEMP_SUFFIX;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tokio_util::sync::CancellationToken;

/// Said where a transfer that was stopped had a file on its way.
pub(crate) const STOPPED: &str = "The transfer was stopped.";

/// Why no copy was kept: the file that is there couldn't be read, as
/// when a program on Windows has it open, or the store couldn't take it.
enum Failed {
    Read(io::Error),
    Save(io::Error),
    /// The transfer was stopped meanwhile.
    Stopped,
}

impl From<io::Error> for Failed {
    fn from(e: io::Error) -> Self {
        Failed::Save(e)
    }
}

/// Bound once per folder from the receiver's own placement.
#[derive(Clone)]
pub(crate) struct Capture {
    history: History,
    root: PathBuf,
    project: String,
    saved: Arc<AtomicU64>,
    /// Set for a pass of a continuous push or pull.
    spare: Option<Arc<Spare>>,
    /// Told once the transfer is over.
    over: CancellationToken,
}

impl Capture {
    pub(super) fn new(history: History, root: &Path, project: &str) -> Self {
        Self {
            history,
            root: root.to_owned(),
            project: project.to_owned(),
            saved: Arc::default(),
            spare: None,
            over: CancellationToken::new(),
        }
    }

    pub(crate) fn for_pass(self, spare: Arc<Spare>) -> Self {
        let spare = Some(spare);
        Self { spare, ..self }
    }

    pub(crate) fn until(self, over: CancellationToken) -> Self {
        Self { over, ..self }
    }

    /// The finished file at `tmp`, for `wrote` once it has its name. Only a
    /// pass needs it.
    pub(crate) fn stamp(&self, tmp: &Path) -> Option<Stamp> {
        self.spare.as_ref().and_then(|_| stamp(tmp))
    }

    /// A file of the transfer is in place at `path`, with the time it was to
    /// have.
    pub(crate) fn wrote(&self, path: &Path, stamp: Option<Stamp>, mtime_ms: i64) {
        if let Some(s) = &self.spare {
            s.wrote(path, stamp, mtime_ms);
        }
    }

    /// How many copies it saved, which is none where nothing was replaced
    /// or the history is off.
    pub(crate) fn saved(&self) -> u64 {
        self.saved.load(Ordering::Relaxed)
    }

    /// A push shows this on the computer that sent the file, so it says
    /// which computer it is about, and what to do there.
    pub(crate) fn before(&self, path: &Path, removed: bool) -> io::Result<()> {
        let spare = self.spare.as_ref();
        if spare.is_some_and(|s| s.covers(path, removed, Instant::now())) {
            return Ok(());
        }
        let before = self.saved();
        let done = self.visit(path, removed);
        // One that is off, or has no room for the file, stands for nothing.
        if let (Some(s), true) = (spare, self.saved() > before) {
            s.kept(path, removed, Instant::now());
        }
        done.map_err(|e| {
            io::Error::other(match e {
                Failed::Stopped => STOPPED.to_owned(),
                Failed::Read(e) => format!(
                    "The receiving computer could not read its copy of the file to keep a recovery copy, so the file was left as it is. If another program has it open there, close it and retry. {e}"
                ),
                Failed::Save(e) => format!(
                    "The receiving computer could not save a recovery copy, so the file was left as it is. Check free space there and Recovery in its Settings → Advanced, then retry. {e}"
                ),
            })
        })
    }

    fn visit(&self, path: &Path, removed: bool) -> Result<(), Failed> {
        let meta = match path.symlink_metadata() {
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                return Ok(());
            }
            other => other.map_err(Failed::Read)?,
        };
        if !self.history.lock().prefs.enabled {
            return Ok(());
        }
        // A folder can have very many files, and none of it goes before this
        // is done with all of them.
        if self.over.is_cancelled() {
            return Err(Failed::Stopped);
        }
        if meta.is_dir() {
            // Removal takes the entire directory, even its ignored files.
            for item in fs::read_dir(path).map_err(Failed::Read)? {
                self.visit(&item.map_err(Failed::Read)?.path(), removed)?;
            }
            return Ok(());
        }
        if !meta.is_file() || path.as_os_str().to_string_lossy().ends_with(TEMP_SUFFIX) {
            return Ok(());
        }
        let relative = path.strip_prefix(&self.root).map_err(io::Error::other)?;
        let Some(rel) = relative.to_str() else {
            self.history.lock().skipped += 1;
            return Ok(());
        };
        let rel = rel.replace(std::path::MAIN_SEPARATOR, "/");
        let mut index = self.history.lock();
        if !index.prefs.enabled {
            return Ok(());
        }
        let h = &self.history;
        h.load(&mut index)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let id = (now.as_nanos() as u64).max(index.last.saturating_add(1));
        let v = Version {
            id,
            project: self.project.clone(),
            root: self.root.clone(),
            rel,
            removed,
            saved_ms: now.as_millis() as i64,
            size: meta.len(),
            modified_ms: crate::manifest::mtime_ms(&meta),
            executable: crate::manifest::is_exec(&meta),
        };
        let head = disk::header(&v)?;
        let charge = disk::charge(v.size.saturating_add(head.len() as u64));
        // One very large file must not evict every usable version.
        if charge > index.limit() {
            index.skipped += 1;
            return Ok(());
        }
        let src = File::open(path).map_err(Failed::Read)?;
        disk::directory(&h.dir, true)?;
        h.prune(&mut index, charge)?;
        // A large file takes a while, in which its user can choose Stop.
        let stopped = || self.over.is_cancelled();
        let whole = disk::save(&h.dir, &h.file(id), &head, src, v.size, &stopped)?;
        if !whole {
            return Err(Failed::Stopped);
        }
        index.last = id;
        index.entries.push_back((Arc::new(v), charge));
        index.used += charge;
        self.saved.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}
