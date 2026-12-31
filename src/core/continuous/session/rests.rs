//! When there is nothing to do for a continuous push or pull, how it ends by
//! that, and what it leaves undone as it ends.

use super::Session;
use super::files::Files;
use crate::core::continuous::words::{Bar, End};
use crate::model::Direction;
use std::time::{Duration, Instant};

/// How often it looks once more at the most, where files are being touched
/// all the time and nothing comes of it.
const LOOKS: u32 = 3;

/// The look before it ends because nothing changed. What it was told until
/// then can be old, as after a night that this computer slept through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LastLook {
    No,
    Due,
    /// It found nothing, as did those right before it. What was saved while
    /// it went on may only be known of by `until`.
    Done {
        looks: u32,
        until: Instant,
    },
}

impl LastLook {
    /// One more found nothing.
    pub(super) fn done(self, until: Instant) -> LastLook {
        let before = match self {
            LastLook::Done { looks, .. } => looks,
            LastLook::No | LastLook::Due => 0,
        };
        let looks = before + 1;
        LastLook::Done { looks, until }
    }

    /// How long it still has to listen. None before the last look, and zero
    /// once nothing speaks against its end.
    pub(super) fn listens(self, now: Instant) -> Option<Duration> {
        match self {
            LastLook::Done { looks, .. } if looks >= LOOKS => Some(Duration::ZERO),
            LastLook::Done { until, .. } => Some(until.saturating_duration_since(now)),
            LastLook::No | LastLook::Due => None,
        }
    }
}

impl Session {
    /// When the next pass is due. While the other computer can't be reached,
    /// `hold` tries it.
    pub(super) fn due(&self) -> Option<Instant> {
        self.plan.due().filter(|_| self.lost.is_none())
    }

    /// Whether the last look would have to wait for its turn, which it isn't
    /// worth: nothing says that anything changed.
    pub(super) fn looks_in_vain(&self) -> bool {
        let changed = self.unsure() || self.plan.waits();
        self.last == LastLook::Due && self.queues.is_some() && !changed
    }

    /// Whether files changed since the last look, as far as anything told.
    /// The first of several that change one soon after the other is all that
    /// it is woken for, and that one can have gone by now.
    fn unsure(&self) -> bool {
        let latest = self.files.as_ref().and_then(Files::latest);
        self.idle.unsure() || latest > self.looked
    }

    /// Nothing changed for as long as its user chose: how it ends by that,
    /// or how long it still listens. None where a last look comes first.
    pub(super) fn rests(&mut self, now: Instant) -> Result<Option<Duration>, End> {
        let Some(after) = self.facts.stops.after() else {
            return Ok(None);
        };
        if self.report.barred.is_some() {
            return Err(match self.what.direction {
                Direction::Push => End::Idle(after),
                Direction::Pull => End::NoNews(after),
            });
        }
        // What is known to have changed goes first, after the rest that
        // follows a long look.
        if self.plan.waits() {
            return Ok(None);
        }
        let listens = self.last.listens(now);
        if listens == Some(Duration::ZERO) || self.looks_in_vain() {
            return Err(End::Idle(after));
        }
        if listens.is_none() {
            self.last = LastLook::Due;
            self.plan.may_have_changed();
        }
        Ok(listens)
    }

    /// It has time left: something changed after all, or its user gave it
    /// more. A look then waits for its turn as any other does.
    pub(super) fn goes_on(&mut self) {
        // What it only heard of can come to nothing, which counts (`LOOKS`).
        // With more time it has a last look of its own.
        if self.last == LastLook::Due || !self.idle.unsure() {
            self.last = LastLook::No;
        }
    }

    /// Why something changed that no pass took, if that is so or may be.
    pub(super) fn waits(&self) -> Option<Bar> {
        let bar = match self.report.barred {
            Some(bar) => bar,
            None if self.queues.is_some() => Bar::Turn,
            // One that was cut short says so.
            None if self.report.cut.is_some() || !self.report.began => return None,
            None => Bar::Stopped,
        };
        let changed = self.plan.waits() || self.unsure();
        // What changes on a computer it doesn't hear from it can't know, and
        // what they failed at nobody saw to.
        let pull = self.what.direction == Direction::Pull && self.report.barred.is_some();
        (changed || pull || bar == Bar::Failing).then_some(bar)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_listens_after_its_last_look_and_looks_a_few_times_at_the_most() {
        let (start, long) = (Instant::now(), Duration::from_secs(5));
        let at = |s| start + Duration::from_secs(s);
        assert_eq!(LastLook::No.listens(start), None);
        let mut last = LastLook::Due.done(start + long);
        assert_eq!(last.listens(at(2)), Some(Duration::from_secs(3)));
        assert_eq!(last.listens(at(9)), Some(Duration::ZERO));
        // Each time it heard of something that then came to nothing.
        for n in 2..LOOKS {
            last = last.done(at(20) + long);
            assert_eq!(last.listens(at(20)), Some(long), "after look {n}");
        }
        assert_eq!(
            last.done(at(40) + long).listens(at(40)),
            Some(Duration::ZERO)
        );
    }
}
