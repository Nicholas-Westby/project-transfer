//! When the folders are looked at next, and what that look is for.

use std::time::Duration;
use tokio::time::Instant;

pub(super) struct Next {
    pub(super) at: Instant,
    /// The system lost track since the last look began. One that goes on just
    /// then can be past what changed.
    lost: bool,
}

impl Next {
    pub(super) fn after(pause: Duration) -> Next {
        Next {
            at: Instant::now() + pause,
            lost: false,
        }
    }

    /// The system lost track of something, and only a look tells whether it
    /// matters: the next one is not later than after `soon`.
    pub(super) fn lost(&mut self, soon: Duration) {
        self.at = self.at.min(Instant::now() + soon);
        self.lost = true;
    }

    /// A look begins. Returns whether it is for what the system lost.
    pub(super) fn begins(&mut self) -> bool {
        std::mem::take(&mut self.lost)
    }

    /// It is done. The next one comes after `usual`, or after `soon` where
    /// something was lost meanwhile.
    pub(super) fn done(&mut self, usual: Duration, soon: Duration) {
        self.at = Instant::now() + if self.lost { soon } else { usual };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOON: Duration = Duration::from_secs(2);
    const USUAL: Duration = Duration::from_secs(60);

    #[tokio::test(start_paused = true)]
    async fn what_is_lost_during_a_look_brings_another_one_soon() {
        let after = |next: &Next| next.at - Instant::now();
        let mut next = Next::after(USUAL);
        next.lost(SOON);
        assert_eq!(after(&next), SOON);
        assert!(next.begins(), "it is for that");
        next.done(USUAL, SOON);
        assert_eq!(after(&next), USUAL);
        assert!(!next.begins());
        next.lost(SOON);
        next.done(USUAL, SOON);
        assert_eq!(after(&next), SOON, "that look can have been past it");
        assert!(next.begins());
        next.done(USUAL, SOON);
        assert_eq!(after(&next), USUAL);
    }
}
