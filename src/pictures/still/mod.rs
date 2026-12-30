//! A picture that the system makes of a file this app can't read, such as
//! a video. Each system has its own way, and none is sure to know the file:
//! having no still is as usual as having one.
//!
//! A file can be made to break what decodes it, and then it breaks the
//! process that does. On Windows and macOS that is one of the system's own
//! (`APART`), so the system gets a file whoever sent it and whoever asks. On
//! Linux it is this app, with all that it may do here. There the system gets
//! a file only once this computer's user has asked to see it (`By::User`),
//! and never because another computer sent it or asks for the still
//! (`By::Other`). What this app reads by itself shows at once everywhere.

use super::{Kind, Picture, Sort};
use egui::ColorImage;
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tracing::warn;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

/// Whether the system reads the file in a process of its own.
pub const APART: bool = system::APART;
/// How long the system may take for one, and how long one waits for those
/// before it. It can't be stopped, only left to itself.
pub const WAIT: Duration = Duration::from_secs(12);
/// How many it may be at work on at once, those included that it was left
/// to: a file made to keep it busy costs no more than this.
const AT_ONCE: usize = 3;

/// On whose account the system gets a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// Another computer's, which sent it or asks for its still.
    Other,
    /// This computer's user chose the file or asked to see it.
    User,
}

/// Who asks for a still.
#[derive(Clone, Copy)]
pub struct Ask<'a> {
    pub by: By,
    /// Whether they still want it. None is begun for a sheet that is closed
    /// or shows the next file, or they would keep that one waiting.
    pub wanted: &'a dyn Fn() -> bool,
}

impl Ask<'static> {
    /// This computer's user, who isn't there to go on to another file.
    pub const USER: Ask<'static> = Ask {
        by: By::User,
        wanted: &|| true,
    };
}

/// Why there is no still yet. There may be one another time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Late {
    /// Its turn didn't come.
    Busy,
    /// The system was still at work on it.
    Slow,
    /// Its turn came once nobody wanted it any more.
    Unwanted,
}

/// Whether the system gets a file on the account of `by`, if it reads it
/// `apart` from this app or in it.
fn may(by: By, apart: bool) -> bool {
    apart || by == By::User
}

/// Whether there may be a still of the file at `path`, which is of `kind`,
/// once this computer's user asks to see it, and none before.
pub fn waits(path: &Path, kind: Kind, by: By) -> bool {
    !may(by, APART) && system::takes(path, kind)
}

/// The still of the file at `path`, which is of `kind`, if the system makes
/// one for who asks. Blocks for at most twice as long as `WAIT`: call it off
/// the window's thread.
pub fn of(path: &Path, kind: Kind, ask: Ask) -> Result<Option<Picture>, Late> {
    if !is_file(path) || !may(ask.by, APART) || !system::takes(path, kind) {
        return Ok(None);
    }
    let path = path.to_path_buf();
    let made = in_time(WAIT, ask.wanted, move || system::made(&path, kind.sort));
    // Not which file it was: that is nobody's to read in a log.
    let (is, long) = (kind.is, WAIT.as_secs());
    match made {
        Err(Late::Busy) => {
            warn!("no still of {is} yet: the system was at work on {AT_ONCE} others for {long} s");
        }
        Err(Late::Slow) => warn!("no still of {is} yet: the system took more than {long} s"),
        Err(Late::Unwanted) | Ok(_) => {}
    }
    Ok(made?.filter(shows).map(|image| Picture::still(kind, image)))
}

/// Whether there is anything to see in `image`. macOS makes an empty one of
/// a picture whose file ends too soon.
fn shows(image: &ColorImage) -> bool {
    image.pixels().iter().any(|p| p.a() > 0)
}

/// Whether a file is at `path`, and no link to one, as a system goes where
/// that leads. Whoever shows a file has looked, but it may have become one
/// since.
fn is_file(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file())
}

/// How long the longest side of a still is at most, in pixels. Of a video
/// it is less, as videos are what most stills are of, and macOS keeps each
/// one it makes with four bytes for every pixel.
fn longest(sort: Sort) -> u32 {
    match sort {
        Sort::Video => 1_024,
        _ => 1_600,
    }
}

/// What `make` returns, on a thread of its own, if its turn comes within
/// `wait`, it is `wanted` by then and it takes no longer than that again.
fn in_time(
    wait: Duration,
    wanted: &dyn Fn() -> bool,
    make: impl FnOnce() -> Result<Option<ColorImage>, Late> + Send + 'static,
) -> Result<Option<ColorImage>, Late> {
    let place = Place::within(wait).ok_or(Late::Busy)?;
    if !wanted() {
        return Err(Late::Unwanted);
    }
    let (done, made) = mpsc::sync_channel(1);
    let works = std::thread::Builder::new().name("still".into());
    let started = works.spawn(move || {
        // Given back also where the system's code panics on the way.
        let _place = place;
        let _ = done.send(make());
    });
    if started.is_err() {
        return Err(Late::Busy);
    }
    match made.recv_timeout(wait) {
        Ok(made) => made,
        Err(RecvTimeoutError::Timeout) => Err(Late::Slow),
        Err(RecvTimeoutError::Disconnected) => Ok(None),
    }
}

/// How many the system is at work on, and what tells that one is done.
static WORKING: Mutex<usize> = Mutex::new(0);
static ONE_DONE: Condvar = Condvar::new();

fn working() -> MutexGuard<'static, usize> {
    WORKING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One of the `AT_ONCE` that the system may be at work on, until dropped.
struct Place;

impl Place {
    /// The next that is free, if one is within `wait`.
    fn within(wait: Duration) -> Option<Place> {
        let taken = ONE_DONE.wait_timeout_while(working(), wait, |n| *n >= AT_ONCE);
        let (mut taken, late) = taken.unwrap_or_else(PoisonError::into_inner);
        if late.timed_out() {
            return None;
        }
        *taken += 1;
        Some(Place)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        *working() -= 1;
        ONE_DONE.notify_one();
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
