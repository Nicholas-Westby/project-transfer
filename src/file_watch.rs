//! Tells that files in a project's folders changed, for a continuous push
//! or pull. What the system says of it (`notify`) is a reason to look and
//! never taken for what changed: it can come twice, late or not at all, and
//! a network drive may say nothing. So a slow look at the folders goes on
//! under it, which finds what the system kept quiet about.

mod debounce;
mod look;
mod next;
mod root;
mod system;
mod watching;

#[cfg(test)]
mod anew_tests;
#[cfg(test)]
mod tests;

pub use debounce::Debounce;

use crate::ignore_rules::Matcher;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::sync::watch;
use tokio_util::sync::{CancellationToken, DropGuard};
use watching::watching;

/// A folder to watch. Nothing that `rules` leave out counts.
#[derive(Clone)]
pub struct Place {
    pub root: PathBuf,
    pub rules: Matcher,
}

#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// Files have to be left alone for this long.
    pub quiet: Duration,
    /// No change waits longer than this for the ones after it.
    pub most: Duration,
    /// How often the folders are looked at where the system tells of
    /// changes, and how often at most each file in them is.
    pub look: Duration,
    /// The same where it doesn't.
    pub often: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Timing {
            quiet: Duration::from_millis(400),
            most: Duration::from_secs(2),
            look: Duration::from_secs(60),
            often: Duration::from_secs(3),
        }
    }
}

impl Timing {
    /// How long after a look that opened every file, which took so long,
    /// the next one of that kind is. The ones between go by the folders'
    /// lists (`Reads`).
    fn closely(&self, took: Duration) -> Duration {
        (took * 500).clamp(self.look, self.look * 10)
    }
}

/// Why changes are only noticed by looking every so often.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slow {
    /// Linux lets a user watch so many folders at a time.
    OutOfWatches,
    /// The system can't tell of changes there.
    Untold,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// Counts up each time files changed and were then left alone. The first
    /// is for the start: what changed before the system was asked to tell,
    /// nobody told of. So does another folder in the place of one.
    pub changes: u64,
    /// Counts up with it where a look found a change that the list of its
    /// folder may not show (`manifest::Reads`).
    pub behind: u64,
    pub slow: Option<Slow>,
    /// Counts up as files begin to change, before anyone can tell whether
    /// they are left alone.
    pub stirs: u64,
    /// When the last one changed, as far as anything told. Nobody is woken
    /// for those that change soon after others.
    pub latest: Option<Instant>,
    /// How long it took to read all of it, once that is done.
    pub took: Option<Duration>,
}

/// What the system is asked to tell of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asks {
    /// All that is in a folder.
    Trees,
    /// Every folder in it by itself, as inotify needs it, and none that the
    /// rules leave out: such a one can hold thousands of folders.
    Each,
    /// Nothing, as it can't.
    Nothing,
}

/// Goes on for as long as it is held.
pub struct FileWatch {
    state: watch::Receiver<State>,
    _stop: DropGuard,
}

impl FileWatch {
    pub fn start(places: Vec<Place>, timing: Timing) -> FileWatch {
        let asks = match cfg!(target_os = "linux") {
            true => Asks::Each,
            false => Asks::Trees,
        };
        FileWatch::by(places, timing, asks)
    }

    fn by(places: Vec<Place>, timing: Timing, asks: Asks) -> FileWatch {
        let (tell, state) = watch::channel(State::default());
        let stop = CancellationToken::new();
        let watching = watching(places, timing, asks, tell);
        let until = stop.clone();
        tokio::spawn(async move {
            tokio::select! {
                () = watching => {}
                () = until.cancelled() => {}
            }
        });
        FileWatch {
            state,
            _stop: stop.drop_guard(),
        }
    }

    pub fn state(&self) -> State {
        *self.state.borrow()
    }

    /// Hears of each new state, also after the watch is gone.
    pub fn heard(&self) -> watch::Receiver<State> {
        self.state.clone()
    }
}
