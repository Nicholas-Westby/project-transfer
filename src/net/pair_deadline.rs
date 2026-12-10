//! How long a pairing waits for a person to answer, which that person can
//! make longer. The other computer is never told: it waits long enough for
//! whatever time is added here (`OTHER_WAIT`).

use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::{Instant, sleep_until};

/// How long a request waits for this computer's user before it goes, and
/// what "More time" adds each time it is pressed.
pub const PAIR_WAIT: Duration = Duration::from_secs(120);
/// How long this computer waits for the other computer's user, who may ask
/// for more time there: long enough that their extra time isn't cut short
/// here.
pub const OTHER_WAIT: Duration = Duration::from_secs(30 * 60);

/// When the wait for this computer's user ends. Clones share it.
#[derive(Clone, Debug)]
pub struct Deadline(Arc<watch::Sender<Instant>>);

impl Deadline {
    /// `PAIR_WAIT` from now.
    pub fn new() -> Deadline {
        Deadline(Arc::new(watch::Sender::new(Instant::now() + PAIR_WAIT)))
    }

    /// `PAIR_WAIT` from now, for a wait that starts only now.
    pub fn restart(&self) {
        self.0.send_replace(Instant::now() + PAIR_WAIT);
    }

    /// Adds `PAIR_WAIT` to what is left.
    pub fn extend(&self) {
        self.0
            .send_modify(|end| *end = (*end).max(Instant::now()) + PAIR_WAIT);
    }

    /// Ends the wait now, as if its time had run out.
    #[cfg(test)]
    pub fn end_now(&self) {
        self.0.send_replace(Instant::now());
    }

    /// How long is left.
    pub fn left(&self) -> Duration {
        self.0.borrow().saturating_duration_since(Instant::now())
    }

    /// Ends once the deadline passes, however often it was moved.
    pub async fn passed(&self) {
        let mut seen = self.0.subscribe();
        loop {
            let end = *seen.borrow_and_update();
            tokio::select! {
                () = sleep_until(end) => {
                    if *self.0.borrow() <= Instant::now() {
                        return;
                    }
                }
                _ = seen.changed() => {}
            }
        }
    }
}

impl Default for Deadline {
    fn default() -> Deadline {
        Deadline::new()
    }
}
