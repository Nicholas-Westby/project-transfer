//! When a continuous push or pull makes its next pass, and when it ends by
//! itself. Every time comes from outside, so that tests need no clock.

use crate::core::run_limits::Moment;
use std::time::{Duration, Instant};

/// How much longer each wait is before something is tried again, where a
/// pass broke off: the other computer may be back any moment.
const BROKE: [u32; 5] = [1, 2, 4, 8, 15];
/// The same for files that couldn't go, such as one that a program keeps
/// open.
const STUCK: [u32; 6] = [1, 2, 5, 10, 30, 60];
/// The longest that the rest after a long look is.
const REST: Duration = Duration::from_secs(30);

/// What a pass is made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum News {
    /// Something may have changed while nobody was told of it.
    Maybe,
    Changed,
}

pub(super) struct Plan {
    /// The first wait before something is tried again.
    again: Duration,
    /// What no pass looked at yet.
    waits: Option<News>,
    /// What the one that is under way looks at.
    taken: Option<News>,
    /// No pass begins sooner.
    not_before: Instant,
    /// Another one is due then, also if nothing changes.
    retry: Option<Instant>,
    /// How many passes in a row didn't bring everything over.
    short: usize,
}

impl Plan {
    /// Whether the last pass came to its end with all of it.
    pub(super) fn went_well(&self) -> bool {
        self.short == 0
    }

    /// Begins with a pass at once: files may wait already.
    pub(super) fn new(now: Instant, again: Duration) -> Plan {
        Plan {
            again,
            waits: Some(News::Changed),
            taken: None,
            not_before: now,
            retry: None,
            short: 0,
        }
    }

    /// When the next pass is due. None while there is nothing to do.
    pub(super) fn due(&self) -> Option<Instant> {
        match self.waits {
            Some(_) => Some(self.not_before),
            None => self.retry.map(|at| at.max(self.not_before)),
        }
    }

    /// Files changed.
    pub(super) fn changed(&mut self) {
        self.waits = Some(News::Changed);
    }

    /// They may have, as far as anybody knows here.
    pub(super) fn may_have_changed(&mut self) {
        self.waits = self.waits.max(Some(News::Maybe));
    }

    /// Whether anything changed that no pass took yet.
    pub(super) fn waits(&self) -> bool {
        self.waits == Some(News::Changed)
    }

    /// Whatever kept a pass from going on is over.
    pub(super) fn at_once(&mut self, now: Instant) {
        self.may_have_changed();
        (self.not_before, self.short) = (now, 0);
    }

    /// A pass begins: what changes from now on is for the next one.
    pub(super) fn begins(&mut self) {
        (self.taken, self.retry) = (self.waits.take(), None);
    }

    /// A pass went through, whose look at both copies took `looked`. The next
    /// one is at least as long away, so that neither computer does nothing
    /// else. `stuck` says that some files couldn't go, or a folder that wasn't
    /// there.
    pub(super) fn went(&mut self, now: Instant, looked: Duration, stuck: bool) {
        self.taken = None;
        self.not_before = now + looked.min(REST);
        self.short = if stuck { self.short + 1 } else { 0 };
        self.retry = stuck.then(|| now + self.wait(&STUCK));
    }

    /// A pass broke off. Returns how many did so in a row.
    pub(super) fn broke(&mut self, now: Instant) -> usize {
        self.short += 1;
        self.gave_way();
        self.not_before = now + self.wait(&BROKE);
        self.short
    }

    /// A pass gave way to a transfer: it goes on once there is room.
    pub(super) fn gave_way(&mut self) {
        self.waits = self.waits.max(self.taken.take());
        self.may_have_changed();
    }

    fn wait(&self, times: &[u32]) -> Duration {
        let at = self.short.clamp(1, times.len()) - 1;
        self.again * times[at]
    }
}

/// How long nothing has changed, for one that ends by itself.
pub(super) struct Idle {
    after: Option<Duration>,
    /// When something last did.
    sure: Moment,
    /// When the system last said so. A pass tells whether it is anything
    /// that counts.
    noticed: Option<Moment>,
}

impl Idle {
    pub(super) fn new(now: Moment, after: Option<Duration>) -> Idle {
        Idle {
            after,
            sure: now,
            noticed: None,
        }
    }

    /// Its user chose another time.
    pub(super) fn set(&mut self, after: Option<Duration>) {
        self.after = after;
    }

    pub(super) fn noticed(&mut self, now: Moment) {
        self.noticed = Some(now);
    }

    /// Whether the system said so since the last pass that came to its end.
    pub(super) fn unsure(&self) -> bool {
        self.noticed.is_some()
    }

    /// A pass broke off with files on their way: it is as if they had just
    /// changed.
    pub(super) fn tried(&mut self, now: Moment) {
        self.sure = now;
    }

    /// A pass looked. `moved` says that something went, and `stays` that
    /// something is in its way: that may have been so all day, and counts
    /// only where the system said that files changed.
    pub(super) fn looked(&mut self, now: Moment, moved: bool, stays: bool) {
        let noticed = self.noticed.take().is_some();
        if moved || (noticed && stays) {
            self.sure = now;
        }
    }

    /// How long until it ends. None for one that doesn't.
    pub(super) fn left(&self, now: Moment) -> Option<Duration> {
        let sure = now.since(self.sure);
        let still = self.noticed.map_or(sure, |at| now.since(at).min(sure));
        Some(self.after?.saturating_sub(still))
    }
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
