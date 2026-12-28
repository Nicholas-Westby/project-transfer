//! When checks for changes run (`watch`): what to check now, or how long to
//! wait. Apart from the app, so the rules can be tested on their own.

use super::watch::Asks;
use crate::model::{InstanceId, ProjectId};
use std::time::Duration;

/// A round younger than this isn't repeated when the window comes forward
/// or the other computer comes back online.
pub(super) const FRESH: Duration = Duration::from_secs(60);
/// However big the projects, rounds take at most about a twentieth of the
/// time: a round that took a minute waits at least twenty.
const SHARE: u32 = 20;
/// While the other computer is offline, how often to look again unasked.
pub(super) const IDLE: Duration = Duration::from_secs(30);
/// The same while a transfer runs. Its end isn't announced, and the checks
/// waiting for it should follow it closely.
pub(super) const BUSY: Duration = Duration::from_secs(2);

/// What the loop sees of the app, read at once.
pub(super) struct Now {
    pub(super) on: bool,
    pub(super) every: Duration,
    pub(super) peer: Option<InstanceId>,
    pub(super) online: bool,
    pub(super) busy: bool,
    /// The projects here that checks cover (`InstanceSettings::checks`).
    pub(super) covered: Vec<ProjectId>,
    /// By the wall clock: timers don't count the time the computer slept.
    pub(super) at_ms: i64,
}

#[derive(Debug, PartialEq)]
pub(super) enum Plan {
    /// Until asked, or until this long has passed.
    Wait(Option<Duration>),
    /// Nothing was asked, and the next round of every one covered is
    /// due in this long.
    Due(Duration),
    /// These projects, with this computer; `all` when they are every one
    /// covered.
    Check {
        peer: InstanceId,
        list: Vec<ProjectId>,
        all: bool,
    },
}

/// What the loop keeps between rounds, about the selected computer.
#[derive(Debug, Default)]
pub(super) struct Round {
    peer: Option<InstanceId>,
    /// When the last round of every one covered started.
    last_ms: Option<i64>,
    /// How long the last two such rounds took. The shorter sets how far
    /// apart rounds must be, so a first round that hashed what later ones
    /// needn't doesn't hold them off.
    took: [Duration; 2],
}

impl Round {
    /// A round of every one covered starts at `at_ms`.
    pub(super) fn started(&mut self, at_ms: i64) {
        self.last_ms = Some(at_ms);
    }

    /// It took `d`.
    pub(super) fn finished(&mut self, d: Duration) {
        self.took = [self.took[1], d];
    }

    /// How long ago the last round started; None when there was none, or
    /// the clock was set back past it.
    fn age(&self, at_ms: i64) -> Option<Duration> {
        let t = self.last_ms?;
        u64::try_from(at_ms - t).ok().map(Duration::from_millis)
    }

    /// Whether the last round is older than `d`, or than a round that long
    /// leaves between rounds.
    fn stale(&self, d: Duration, at_ms: i64) -> bool {
        self.age(at_ms).is_none_or(|age| age >= self.gap(d))
    }

    /// How long until a round is due, every `every`.
    fn until(&self, every: Duration, at_ms: i64) -> Duration {
        self.age(at_ms)
            .map_or(Duration::ZERO, |age| self.gap(every).saturating_sub(age))
    }

    fn gap(&self, d: Duration) -> Duration {
        d.max(self.took[0].min(self.took[1]) * SHARE)
    }
}

/// What to check given `now` and what was asked, or how long to wait.
pub(super) fn decide(now: &Now, asks: &mut Asks, r: &mut Round) -> Plan {
    if r.peer != now.peer {
        // What was learned about another computer says nothing here.
        *r = Round {
            peer: now.peer,
            ..Round::default()
        };
    }
    let (Some(peer), true, false) = (now.peer, now.on, now.covered.is_empty()) else {
        // Nothing can be checked, so what was asked lapses.
        *asks = Asks::default();
        return Plan::Wait(None);
    };
    // What was asked waits for these.
    if !now.online {
        return Plan::Wait(Some(IDLE));
    }
    if now.busy {
        return Plan::Wait(Some(BUSY));
    }
    let fresh = std::mem::take(&mut asks.fresh) && r.stale(FRESH, now.at_ms);
    let all = std::mem::take(&mut asks.all) || fresh || r.stale(now.every, now.at_ms);
    let asked = std::mem::take(&mut asks.projects);
    let rest = now.covered.iter().copied().filter(|_| all);
    let mut list: Vec<ProjectId> = Vec::new();
    for p in asked.into_iter().chain(rest) {
        // Asked twice, such as while a transfer ran: once.
        if now.covered.contains(&p) && !list.contains(&p) {
            list.push(p);
        }
    }
    if list.is_empty() {
        return Plan::Due(r.until(now.every, now.at_ms));
    }
    Plan::Check { peer, list, all }
}

#[cfg(test)]
#[path = "watch_plan_tests.rs"]
mod tests;
