//! Where the files of received notes are on this computer, and how much
//! room they may take.

use super::{Attached, check, settle};
use crate::manifest::{Entry, Kind};
use crate::model::Os;
use crate::run_files::free_room;
use crate::units;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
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
    room: Mutex<Room>,
}

#[derive(Debug, Default)]
struct Room {
    /// What all of them come to, those that couldn't be removed included.
    taken: u64,
    /// What of it is on its way still, which the disk doesn't show yet.
    coming: u64,
    /// The app is quitting, so no more come.
    closed: bool,
}

/// The files of one received note, removed once nothing has them any more.
#[derive(Debug)]
pub struct Kept {
    pub path: PathBuf,
    bytes: u64,
    /// All of them came.
    here: AtomicBool,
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
        self.came();
        let (path, bytes, shelf) = (self.path.clone(), self.bytes, self.shelf.clone());
        std::thread::spawn(move || {
            if removed(&path) {
                let mut room = lock(&shelf.room);
                room.taken = room.taken.saturating_sub(bytes);
            }
        });
    }
}

/// Whether nothing is at `path` any more.
fn removed(path: &Path) -> bool {
    match std::fs::remove_dir_all(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            tracing::warn!("couldn't remove a note's files at {}: {e}", path.display());
            false
        }
        _ => true,
    }
}

impl Shelf {
    /// The place for them in the data home `home`. Notes last until the app
    /// quits, so what an earlier start left there goes.
    pub fn open(home: &Path) -> Arc<Shelf> {
        let shelf = Shelf {
            root: home.join(FOLDER),
            room: Mutex::default(),
        };
        removed(&shelf.root);
        Arc::new(shelf)
    }

    /// Removes all of them, as the app quits, and lets no more in.
    pub fn clear(&self) {
        lock(&self.room).closed = true;
        // A file that was just coming in can be written into a folder as it
        // is emptied, which then can't be removed.
        for _ in 0..10 {
            if removed(&self.root) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Room for `items`, with their folders made, or why there is none, in
    /// words for the computer that sends them.
    pub fn room(self: &Arc<Self>, items: &[Entry]) -> Result<Arc<Kept>, String> {
        let bytes = check(items, Os::current())?;
        let unmade =
            |e: std::io::Error| format!("The other computer couldn't make a folder for them: {e}.");
        {
            let mut room = lock(&self.room);
            if room.closed {
                return Err("The other computer is quitting Project Transfer.".into());
            }
            make_dir(&self.root, true).map_err(unmade)?;
            if room.taken.saturating_add(bytes) > MAX_KEPT {
                return Err(format!(
                    "The files of the notes there would come to more than {}. Clear a note with \
                     files there first.",
                    units::size(MAX_KEPT)
                ));
            }
            if let Some(free) = free_room(&self.root)
                && free < room.coming.saturating_add(bytes).saturating_add(KEEP_FREE)
            {
                return Err(format!(
                    "The disk there has {} free, and {} of files would leave less than {} of it. \
                     Make room on it, then try again.",
                    units::size(free),
                    units::size(bytes),
                    units::size(KEEP_FREE)
                ));
            }
            room.taken += bytes;
            room.coming += bytes;
        }
        // From here on it goes again, whatever happens.
        let kept = Arc::new(Kept {
            path: self.root.join(Uuid::new_v4().to_string()),
            bytes,
            here: AtomicBool::new(false),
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
    /// They are on the disk now, or never will be.
    fn came(&self) {
        if !self.here.swap(true, Ordering::Relaxed) {
            let mut room = lock(&self.shelf.room);
            room.coming = room.coming.saturating_sub(self.bytes);
        }
    }

    /// What the note shows of `items`, once all of them came: each with the
    /// time its original has.
    pub fn attached(self: &Arc<Self>, items: &[Entry]) -> Vec<Attached> {
        self.came();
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
                        // Not which file: no name of a note's is logged.
                        let note = self.path.display();
                        tracing::warn!("couldn't set the time of a file in {note}: {e}");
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
