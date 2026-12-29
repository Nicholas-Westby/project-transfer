//! Notes with files, and ones that take the place of an earlier one:
//! sending one, which its user can stop, taking one in, and saving what
//! came with it to a folder.
use super::scratchpad::{Problem, problem};
use super::scratchpad_send::{Copy, Takes, UNSURE, delivered};
use super::{Core, lock};
use crate::manifest;
use crate::model::InstanceId;
use crate::net::NoteFiles;
use crate::protocol::Response;
use crate::scratchpad::files::{Attached, Kept, Load, copy_into, gather};
use crate::scratchpad::{Delivery, Done, Entry, spare};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

/// How long a file may stand still on its way, and the other computer take
/// to answer once all of them are there.
const STALL: Duration = Duration::from_secs(60);

/// The bytes of a note's files on their way, for the window that sent it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sending {
    pub request: Uuid,
    pub done: u64,
    pub total: u64,
}

/// Work on the disk, off the threads that everything else waits for.
async fn on_disk<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, Problem> {
    let done = tokio::task::spawn_blocking(work).await;
    let done = done.unwrap_or_else(|_| Err("The files couldn't be read. Try again.".into()));
    done.map_err(|why| (400, why))
}

/// Waits until the files of a cleared note are off the disk, unless something
/// still has them, such as the note open in the window.
pub(super) async fn gone(files: Vec<(Weak<Kept>, PathBuf)>) {
    // A large folder may take longer, and is no reason to keep a program.
    let by = tokio::time::Instant::now() + Duration::from_secs(5);
    for (kept, path) in files {
        while kept.strong_count() == 0 && path.exists() && tokio::time::Instant::now() < by {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

impl Core {
    /// What keeps the files that came with the note `id`, and where.
    pub(super) fn going(&self, id: Uuid) -> Vec<(Weak<Kept>, PathBuf)> {
        let s = self.ui.lock();
        let note = s.scratchpad.iter().filter(|e| e.id == id);
        let kept = note.flat_map(Entry::files).filter_map(|f| f.kept.as_ref());
        kept.map(|k| (Arc::downgrade(k), k.path.clone())).collect()
    }

    /// Sends `copy`. `request` is what the window asked by; None for a
    /// program.
    pub(super) async fn send_with_files(
        &self,
        copy: Copy,
        request: Option<Uuid>,
    ) -> Result<Done, Problem> {
        let Copy {
            to,
            note,
            files,
            replaces,
        } = copy;
        let takes = match replaces {
            Some(_) => Takes::Replacement,
            None => Takes::Files,
        };
        let stop = CancellationToken::new();
        if let Some(id) = request {
            lock(&self.note_sends).insert(id, stop.clone());
            // It can be stopped from the start: a large folder takes a while to
            // look through, and so does a computer that doesn't answer.
            self.ui.update(|s| {
                s.note_sending = Some(Sending {
                    request: id,
                    done: 0,
                    total: 0,
                });
            });
        }
        let moved = Arc::new(AtomicU64::new(0));
        // The other computer has all of it, or is about to.
        let whole = AtomicBool::new(false);
        let sent = async {
            // The copies that came with a note stay while they are read.
            let all = files.clone();
            let parcel = on_disk(move || gather(&all)).await?;
            let opened = tokio::time::timeout(Duration::from_secs(15), self.note_line(to, takes));
            let mut conn = opened.await.map_err(|_| late())??;
            // From here on it is the other computer that is waited for.
            moved.fetch_add(1, Ordering::Relaxed);
            let tell = |done, total| {
                moved.fetch_add(1, Ordering::Relaxed);
                whole.store(done >= total, Ordering::Relaxed);
                if let Some(request) = request {
                    let sending = Sending {
                        request,
                        done,
                        total,
                    };
                    self.ui.update(|s| s.note_sending = Some(sending));
                }
            };
            let sent = conn.send_note_files(note, &parcel, replaces, tell).await;
            let answer = sent.map_err(|e| lost(&e, files.is_empty()))?;
            delivered(answer).map(|id| Done::Sent(id, parcel.left_out))
        };
        let result = tokio::select! {
            r = sent => r,
            () = stop.cancelled() => match whole.load(Ordering::Relaxed) {
                true => Err(problem(502, UNSURE)),
                false => Ok(Done::Stopped),
            },
            () = stalled(&moved) => Err(late()),
        };
        if let Some(id) = request {
            lock(&self.note_sends).remove(&id);
            self.ui.update(|s| {
                s.note_sending = s.note_sending.filter(|n| n.request != id);
            });
        }
        result
    }

    /// Stops the sending that the window asked for as `request`.
    pub(super) fn stop_note(&self, request: Uuid) {
        if let Some(stop) = lock(&self.note_sends).get(&request) {
            stop.cancel();
        }
    }

    pub(super) async fn copy_note_files(
        &self,
        files: Vec<Attached>,
        to: PathBuf,
    ) -> Result<Done, Problem> {
        let at = to.clone();
        let count = on_disk(move || copy_into(&files, &at)).await?;
        Ok(Done::Copied(count, to))
    }

    /// Lets files go that only earlier versions of notes have, the oldest
    /// first and no more than it takes, if there is no room for `items`.
    async fn make_room(&self, items: &[manifest::Entry]) {
        // Those that no computer takes get no room, whatever goes.
        let Ok(more) = Load::of(items) else {
            return;
        };
        let all = spare(&self.ui.lock().scratchpad);
        let (mut going, mut less) = (Vec::new(), Load::default());
        for kept in all {
            if self.shelf.fits(more, less) {
                break;
            }
            less = less.and(kept.load());
            going.push(kept);
        }
        // There is room already, or wouldn't be with all of them gone.
        if going.is_empty() || !self.shelf.fits(more, less) {
            return;
        }
        self.ui.update(|s| {
            for e in Arc::make_mut(&mut s.scratchpad) {
                going.iter().for_each(|kept| e.let_go(kept));
            }
        });
        drop(going);
        // They are off the disk a moment later: a frame that is being drawn
        // has them until it is done. An open draft may keep some for good.
        let by = Instant::now() + Duration::from_secs(5);
        while !self.shelf.fits(more, Load::default()) && Instant::now() < by {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// Takes in a note with files from a paired computer, off the loop that
    /// hears the network: the files can take minutes.
    pub(super) fn note_files_for_peer(&self, ask: NoteFiles) {
        let core = self.clone();
        tokio::spawn(async move {
            let NoteFiles {
                peer,
                fingerprint,
                note,
                items,
                replaces,
                room,
                came,
                reply,
            } = ask;
            // One without any is a note like any other, which has a text.
            let some = !items.is_empty();
            let admitted = core.admit_note(peer, &fingerprint, note, some, replaces);
            let note = match admitted.await {
                Ok(note) => note,
                Err(no) => return drop(room.send(Err(no))),
            };
            let mut kept = None;
            if some {
                core.make_room(&items).await;
                let (shelf, all) = (core.shelf.clone(), items.clone());
                match on_disk(move || shelf.room(&all)).await {
                    Ok(place) => kept = Some(place),
                    Err((_, why)) => {
                        let no = Box::new(Response::Scratchpad(Delivery::Refused(why)));
                        return drop(room.send(Err(no)));
                    }
                }
            }
            if room.send(Ok(kept.clone())).is_err() {
                return;
            }
            // Dropping `reply` tells the one that takes them in to hang up.
            tokio::select! {
                came = came => if came.is_err() { return },
                () = core.note_refused(peer, &fingerprint) => return,
            }
            let its = move || Ok(kept.map_or_else(Vec::new, |k| k.attached(&items)));
            let Ok(files) = on_disk(its).await else {
                return;
            };
            let kept = core.keep_note(peer, &fingerprint, note, files, replaces);
            let _ = reply.send(kept.await);
        });
    }
}

impl Core {
    /// Ends once `peer` may no longer add a note: its files can take hours.
    async fn note_refused(&self, peer: InstanceId, fingerprint: &str) {
        while self.takes_notes(peer, fingerprint).await {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
}

/// Why a note with files, or one that is `text` alone in the place of
/// another, may not have arrived.
fn lost(e: &anyhow::Error, text: bool) -> Problem {
    let why = format!("{e:#}");
    // A file here that changed or is gone is told as it is.
    if why.contains("The note wasn't sent.") {
        return (409, why);
    }
    problem(
        502,
        match text {
            true => {
                "The connection was lost, so the other computer may still have the note as it \
                 was. Send it again: the same text adds no version."
            }
            false => {
                "The connection was lost, so the files may not have arrived. Check the other \
                 scratchpad before retrying."
            }
        },
    )
}

fn late() -> Problem {
    problem(
        504,
        "The other computer stopped answering. Check its scratchpad before retrying.",
    )
}

/// Ends once nothing moved for `STALL`. Going through a large folder before
/// anything is sent is no stall.
async fn stalled(moved: &AtomicU64) {
    let (mut seen, mut since) = (0, Instant::now());
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let now = moved.load(Ordering::Relaxed);
        if now != seen || now == 0 {
            (seen, since) = (now, Instant::now());
        } else if since.elapsed() >= STALL {
            return;
        }
    }
}
