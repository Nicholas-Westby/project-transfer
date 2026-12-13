//! The proposal chime and fixed notification sounds share a speaker.
//! The app never synthesizes speech or reads a sender's text aloud.
//!
//! The app plays sounds itself, in its own process, and never starts one
//! to play them. Playing is best effort: a computer without sound, or
//! without the library it plays through, logs why and stays quiet.

pub mod chime;
mod notifications;
mod play;

use std::sync::atomic::{AtomicUsize, Ordering};

/// Where the app's sounds go: this computer's speakers, or nowhere for a
/// copy of the app without a window, such as one a test starts. Either
/// counts what it was asked to play.
pub struct Speaker {
    heard: bool,
    played: AtomicUsize,
}

impl Speaker {
    pub fn real() -> Speaker {
        Speaker {
            heard: true,
            played: AtomicUsize::new(0),
        }
    }

    pub fn silent() -> Speaker {
        Speaker {
            heard: false,
            played: AtomicUsize::new(0),
        }
    }

    /// Plays the chime, without waiting for it to end.
    pub fn chime(&self) {
        self.played.fetch_add(1, Ordering::Relaxed);
        if self.heard {
            play::wav(chime::wav());
        }
    }

    pub fn notification(
        &self,
        style: crate::notifications::Sound,
        kind: crate::notifications::Kind,
    ) {
        if let Some(wav) = notifications::clip(style, kind) {
            self.played.fetch_add(1, Ordering::Relaxed);
            if self.heard {
                play::wav(wav);
            }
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
