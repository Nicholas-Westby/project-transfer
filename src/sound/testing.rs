//! A player for tests that nobody hears: it says which sound it was given,
//! and the sound lasts until the test ends it.

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// The test's side of the player.
pub(crate) struct Held {
    started: Receiver<&'static [u8]>,
    end: Sender<()>,
}

/// A player to give a speaker, and what the test holds it by.
pub(crate) fn held() -> (impl Fn(&'static [u8]) + Send + Sync + 'static, Held) {
    let (start, started) = channel();
    let (end, ended) = channel();
    let ended = Mutex::new(ended);
    let play = move |clip| {
        // Either fails only once the test is over and has let go of `Held`.
        let _ = start.send(clip);
        let _ = ended.lock().unwrap().recv();
    };
    (play, Held { started, end })
}

impl Held {
    /// The next sound to start.
    pub(crate) fn next(&self) -> &'static [u8] {
        let wait = Duration::from_secs(10);
        self.started.recv_timeout(wait).expect("no sound came")
    }

    /// Ends the sound that plays.
    pub(crate) fn end(&self) {
        self.end.send(()).unwrap();
    }

    /// Ends the sound that plays, which has to be the last.
    pub(crate) fn end_last(&self) {
        self.end();
        let after = self.started.recv_timeout(super::line::GAP * 3);
        assert!(after.is_err(), "another sound came");
    }
}
