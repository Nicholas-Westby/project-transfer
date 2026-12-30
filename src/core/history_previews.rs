//! What shows of the files of a run, for the history. They are read before
//! the command starts, which can change them and whose end removes the
//! copies it got, and made into small previews beside it.

use super::StateHandle;
use super::history_files::{Files, Kept, Slot};
use crate::net::FilePart;
use crate::pictures::MAX_PIXELS;
use crate::pictures::still::Ask;
use crate::run_files::{Preview, online};
use crate::viewer::media::Why;
use crate::viewer::part_of;
use std::fs::File;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// The most that is read before a run starts, of one file and in all, as
/// the run waits for it. Of what another computer sent, no more is read.
const OF_A_FILE: u64 = 8 * 1024 * 1024;
const OF_A_RUN: u64 = 24 * 1024 * 1024;
/// The most pixels of a picture that nobody here chose or looked at. A few
/// bytes can say that they are millions, and another computer can start run
/// after run with twelve such files.
const UNSEEN: u64 = 16_000_000;
/// How often the system is asked for a still that it has no time for.
const TRIES: u8 = 3;
/// The most that waits to be made into previews. Another computer can start
/// many runs and give each many files, so one counts at least `LEAST`,
/// however small it is.
const WAITING: u64 = 64 * 1024 * 1024;
const LEAST: u64 = 1024 * 1024;

pub(super) struct Unread {
    pub(super) slot: Slot,
    /// Where it is read before the run starts.
    pub(super) at: PathBuf,
    /// Where this computer's user has it. One that another computer sent has
    /// no such place. Only what this app reads by itself shows of that one:
    /// its copy goes as the run ends, and nobody here asked to see it.
    pub(super) own: Option<PathBuf>,
    /// What its user looked at of it before the run.
    pub(super) seen: Option<Arc<Preview>>,
}

impl Files {
    /// Reads them, and has a preview made of each after that. Call it while
    /// they are there and nothing can change them yet.
    pub(super) async fn keep(&mut self, ui: &StateHandle) {
        let unread = std::mem::take(&mut self.unread);
        if unread.is_empty() {
            return;
        }
        let ui = ui.clone();
        // It waits on the disk, which the runtime's threads mustn't.
        let _ = tokio::task::spawn_blocking(move || make(read(unread, OF_A_RUN), ui)).await;
    }
}

/// One whose preview is still to be made.
struct Job {
    part: Option<FilePart>,
    own: Option<PathBuf>,
    seen: Option<Arc<Preview>>,
    _room: Room,
}

/// The part of `WAITING` that a file takes until its preview is made.
struct Room {
    bytes: u64,
    waits: &'static AtomicU64,
}

/// What waits to be made just now.
static WAITS: AtomicU64 = AtomicU64::new(0);

impl Room {
    fn take(waits: &'static AtomicU64, bytes: u64) -> Option<Room> {
        let bytes = bytes.max(LEAST);
        let room = Room { bytes, waits };
        let before = waits.fetch_add(bytes, Ordering::SeqCst);
        // Given back as it is dropped.
        (before + bytes <= WAITING).then_some(room)
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        self.waits.fetch_sub(self.bytes, Ordering::SeqCst);
    }
}

/// Reads at most `left` bytes of all of them.
fn read(files: Vec<Unread>, mut left: u64) -> Vec<(Slot, Job)> {
    let each = files.into_iter().filter_map(|f| {
        let most = OF_A_FILE.min(left);
        let meta = std::fs::metadata(&f.at).ok();
        let size = meta.as_ref().map_or(0, |m| m.len());
        let Some(room) = Room::take(&WAITS, size.min(most)) else {
            f.slot.set(Kept::Nothing);
            return None;
        };
        // One that its user saw is read already, opening a pipe would wait
        // for whoever writes to it, and what a cloud folder keeps elsewhere
        // would be fetched for this.
        let is_here = meta.is_some_and(|m| m.is_file() && !online(&m));
        let reads = f.seen.is_none() && most > 0 && is_here;
        let part = reads.then(|| start_of(&f.at, most)).flatten();
        left -= part.as_ref().map_or(0, |p| p.bytes.len() as u64);
        let job = Job {
            part,
            own: f.own,
            seen: f.seen,
            _room: room,
        };
        Some((f.slot, job))
    });
    each.collect()
}

/// What this app can show the file at `path` by, in at most `most` bytes.
fn start_of(path: &Path, most: u64) -> Option<FilePart> {
    part_of(File::open(path).ok()?, most).ok()
}

/// Makes the previews of a run on a thread of its own, one run after the
/// other.
fn make(jobs: Vec<(Slot, Job)>, ui: StateHandle) {
    static ONE: Mutex<()> = Mutex::new(());
    let slots: Vec<Slot> = jobs.iter().map(|(slot, _)| slot.clone()).collect();
    let work = move || {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        for (slot, job) in jobs {
            let made = catch_unwind(AssertUnwindSafe(|| job.made()));
            let preview = made.ok().flatten();
            ui.update(|s| s.history.keep_file(&slot, preview));
        }
    };
    let thread = std::thread::Builder::new().name("history previews".into());
    if thread.spawn(work).is_err() {
        slots.iter().for_each(|slot| slot.set(Kept::Nothing));
    }
}

impl Job {
    fn made(self) -> Option<Preview> {
        if let Some(seen) = self.seen {
            return Some(seen.for_history());
        }
        let most = if self.own.is_some() {
            MAX_PIXELS
        } else {
            UNSEEN
        };
        let made = self.part.map(|part| Preview::of_part(part, most));
        match self.own {
            // A video, or more than was read before the run.
            Some(own) if made.as_ref().is_none_or(Preview::lacks_still) => {
                let mut all = Preview::of_file(&own, Ask::USER);
                for _ in 1..TRIES {
                    if all.why() == Some(Why::Late) {
                        all = Preview::of_file(&own, Ask::USER);
                    }
                }
                // It may have gone meanwhile.
                match all.failed() {
                    true => made,
                    false => Some(all.for_history()),
                }
            }
            _ => made,
        }
    }
}

#[cfg(test)]
#[path = "history_previews_tests.rs"]
mod tests;
