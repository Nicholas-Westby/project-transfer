//! One sound at a time: spoken labels over each other can't be told
//! apart, and chimes blur. A sound that comes while another plays waits
//! for it to end. What waits is heard once however often it was asked
//! for, so a burst of messages makes a few seconds of sound, not a minute.

use crate::notifications::Kind;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// The quiet after a sound, so that the next is heard as another one.
pub(super) const GAP: Duration = Duration::from_millis(250);

/// A WAV file the app has.
type Clip = &'static [u8];

/// What a sound says, in the order waiting ones play: what asks the most
/// of this computer's user first. None is cut short for another, so an
/// urgent one waits for one sound at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Cue {
    Urgent,
    /// The chime: a proposal, a run to approve or a request to pair.
    Request,
    Success,
    Info,
}

impl From<Kind> for Cue {
    fn from(kind: Kind) -> Cue {
        match kind {
            Kind::Urgent => Cue::Urgent,
            Kind::Success => Cue::Success,
            Kind::Info => Cue::Info,
        }
    }
}

pub(super) struct Line {
    /// Plays a clip and returns once it has ended.
    play: Box<dyn Fn(Clip) + Send + Sync>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// The latest clip for each, as this computer's user may have picked
    /// other sounds since the one before.
    waiting: BTreeMap<Cue, Clip>,
    /// Whether a thread plays them. It ends once nothing waits.
    playing: bool,
}

impl Line {
    pub fn new(play: impl Fn(Clip) + Send + Sync + 'static) -> Arc<Line> {
        Arc::new(Line {
            play: Box::new(play),
            state: Mutex::default(),
        })
    }

    /// Plays `clip` now, or once its turn comes. Returns without waiting.
    pub fn ask(self: &Arc<Line>, cue: Cue, clip: Clip) {
        let mut state = self.state();
        state.waiting.insert(cue, clip);
        if state.playing {
            return;
        }
        let line = self.clone();
        let thread = std::thread::Builder::new().name("sound".into());
        match thread.spawn(move || line.play_waiting()) {
            Ok(_) => state.playing = true,
            Err(e) => {
                // Kept for the next sound's thread, it would be old news.
                state.waiting.clear();
                tracing::warn!("could not start the thread that plays sounds: {e}");
            }
        }
    }

    /// Drops the waiting sounds, other than those to `keep`.
    pub fn drop_waiting(&self, keep: impl Fn(Cue) -> bool) {
        self.state().waiting.retain(|cue, _| keep(*cue));
    }

    fn play_waiting(&self) {
        while let Some(clip) = self.next() {
            (self.play)(clip);
            std::thread::sleep(GAP);
        }
    }

    /// The clip whose turn it is. Without one the thread is done, which is
    /// said under the same lock, so a sound that comes just then starts
    /// another thread rather than wait for this one.
    fn next(&self) -> Option<Clip> {
        let mut state = self.state();
        let next = state.waiting.pop_first();
        state.playing = next.is_some();
        next.map(|(_, clip)| clip)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }
}

#[cfg(test)]
#[path = "line_tests.rs"]
mod tests;
