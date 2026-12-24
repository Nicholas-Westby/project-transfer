//! The chime and the fixed notification sounds share a speaker,
//! which plays one at a time (`line`).
//! The app never synthesizes speech or reads a sender's text aloud.
//!
//! The app plays sounds itself, in its own process, and never starts one
//! to play them. Playing is best effort: a computer without sound, or
//! without the library it plays through, logs why and stays quiet.

pub mod chime;
mod line;
mod notifications;
mod play;
#[cfg(target_os = "linux")]
pub(crate) use play::speech;
#[cfg(test)]
pub(crate) mod testing;

use line::{Cue, Line};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Where the app's sounds go: this computer's speakers, or nowhere for a
/// copy of the app without a window, such as one a test starts. Either
/// counts what it was asked to play.
pub struct Speaker {
    /// None where nobody hears them.
    line: Option<Arc<Line>>,
    played: AtomicUsize,
}

impl Speaker {
    pub fn real() -> Speaker {
        Speaker::through(play::wav)
    }

    /// One whose sounds go through `play`, which returns once the sound it
    /// was given has ended.
    pub(crate) fn through(play: impl Fn(&'static [u8]) + Send + Sync + 'static) -> Speaker {
        Speaker {
            line: Some(Line::new(play)),
            played: AtomicUsize::new(0),
        }
    }

    pub fn silent() -> Speaker {
        Speaker {
            line: None,
            played: AtomicUsize::new(0),
        }
    }

    /// Plays the chime, or puts it in line, without waiting for it to end.
    pub fn chime(&self) {
        self.played.fetch_add(1, Ordering::Relaxed);
        if let Some(line) = &self.line {
            line.ask(Cue::Request, chime::wav());
        }
    }

    pub fn notification(
        &self,
        style: crate::notifications::Sound,
        kind: crate::notifications::Kind,
    ) {
        if let Some(wav) = notifications::clip(style, kind) {
            self.played.fetch_add(1, Ordering::Relaxed);
            if let Some(line) = &self.line {
                line.ask(kind.into(), wav);
            }
        }
    }

    /// Drops every sound still waiting, for a user who wants no more. The
    /// one that plays is over in under two seconds.
    pub fn hush(&self) {
        if let Some(line) = &self.line {
            line.drop_waiting(|_| false);
        }
    }

    /// Drops the notification sounds still waiting. The chime is not one:
    /// it says that something waits for an answer.
    pub fn hush_notifications(&self) {
        if let Some(line) = &self.line {
            line.drop_waiting(|cue| cue == Cue::Request);
        }
    }

    /// How many sounds it was asked to play.
    pub fn played(&self) -> usize {
        self.played.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_silent_speaker_counts_what_it_would_have_played() {
        let quiet = Speaker::silent();
        quiet.chime();
        quiet.chime();
        assert_eq!(quiet.played(), 2);
    }
}
