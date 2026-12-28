//! Where the files of received notes are on this computer, and how much
//! room they may take.

use super::{Attached, check, settle};
use crate::manifest::{Entry, Kind};
use crate::model::Os;
use crate::run_files::free_room;
use crate::units;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use uuid::Uuid;

/// The folder in the data home that holds them.
const FOLDER: &str = "scratchpad-files";
/// The most those of all notes come to.
const MAX_KEPT: u64 = 8_000_000_000;
/// What stays free on the disk for everything else.
const KEEP_FREE: u64 = 1_000_000_000;

#[derive(Debug)]
pub struct Shelf {
    root: PathBuf,
    taken: Mutex<u64>,
}

/// The files of one received note, removed once nothing has them any more.
#[derive(Debug)]
pub struct Kept {
    pub path: PathBuf,
    bytes: u64,
    shelf: Arc<Shelf>,
}

impl PartialEq for Kept {
    fn eq(&self, other: &Kept) -> bool {
        self.path == other.path
    }
}

impl Eq for Kept {}

impl Drop for Kept {
    fn drop(&mut self) {
        // The window may be what lets go of it, and a large folder takes a
        // while to remove.
        let (path, bytes, shelf) = (self.path.clone(), self.bytes, self.shelf.clone());
        std::thread::spawn(move || {
            remove(&path);
            let mut taken = lock(&shelf.taken);
            *taken = taken.saturating_sub(bytes);
        });
    }
}

fn remove(path: &Path) {
    match std::fs::remove_dir_all(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            tracing::warn!("couldn't remove a note's files at {}: {e}", path.display());
        }
        _ => {}
    }
}

impl Shelf {
    /// The place for them in the data home `home`. Notes last until the app
    /// quits, so what an earlier start left there goes.
    pub fn open(home: &Path) -> Arc<Shelf> {
        let shelf = Shelf {
            root: home.join(FOLDER),
            taken: Mutex::new(0),
        };
        shelf.clear();
        Arc::new(shelf)
    }

    /// Removes all of them, as the app quits.
    pub fn clear(&self) {
        remove(&self.root);
    }

    /// Room for `items`, with their folders made, or why there is none, in
    /// words for the computer that sends them.
    pub fn room(self: &Arc<Self>, items: &[Entry]) -> Result<Arc<Kept>, String> {
        let bytes = check(items, Os::current())?;
        let unmade =
            |e: std::io::Error| format!("The other computer couldn't make a folder for them: {e}.");
        make_dir(&self.root, true).map_err(unmade)?;
        {
            let mut taken = lock(&self.taken);
            if taken.saturating_add(bytes) > MAX_KEPT {
                return Err(format!(
                    "The files of the notes there would come to more than {}. Clear a note with \
                     files there first.",
                    units::size(MAX_KEPT)
                ));
            }
            // Others may still be on their way, not on the disk yet.
            if let Some(free) = free_room(&self.root)
                && free < taken.saturating_add(bytes).saturating_add(KEEP_FREE)
            {
                return Err(format!(
                    "The disk there has {} free, which is too little for {} of files. Make room \
                     on it, then try again.",
                    units::size(free),
                    units::size(bytes)
                ));
            }
            *taken += bytes;
        }
        // From here on it goes again, whatever happens.
        let kept = Arc::new(Kept {
            path: self.root.join(Uuid::new_v4().to_string()),
            bytes,
            shelf: self.clone(),
        });
        make_dir(&kept.path, false).map_err(unmade)?;
        for item in items.iter().filter(|i| i.kind == Kind::Dir) {
            make_dir(&kept.path.join(&item.rel), false).map_err(unmade)?;
        }
        Ok(kept)
    }
}

impl Kept {
    /// What the note shows of `items`, once all of them came: each with the
    /// time its original has.
    pub fn attached(self: &Arc<Self>, items: &[Entry]) -> Vec<Attached> {
        let mut all: Vec<Attached> = Vec::new();
        for item in items {
            let at = self.path.join(&item.rel);
            let (bytes, files) = match item.kind {
                Kind::File {
                    size,
                    mtime_ms,
                    exec,
                } => {
                    let file = std::fs::OpenOptions::new().write(true).open(&at);
                    if let Err(e) = file.and_then(|f| settle(&f, mtime_ms, exec)) {
                        tracing::warn!("couldn't set the time of {}: {e}", at.display());
                    }
                    (size, 1)
                }
                _ => (0, 0),
            };
            match item.rel.split_once('/') {
                None => all.push(Attached {
                    name: item.rel.clone(),
                    path: at,
                    folder: item.kind == Kind::Dir,
                    bytes: Some(bytes),
                    files: Some(files),
                    kept: Some(self.clone()),
                }),
                Some((top, _)) => {
                    if let Some(a) = all.iter_mut().find(|a| a.name == top) {
                        a.bytes = a.bytes.map(|b| b + bytes);
                        a.files = a.files.map(|f| f + files);
                    }
                }
            }
        }
        all
    }
}

/// A folder that only this user opens.
fn make_dir(at: &Path, parents: bool) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(parents);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(at)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
