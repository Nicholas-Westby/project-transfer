//! Minimum intervals belong to the project on the computer doing the work.
//! Starts last for the app session, independently of output or history.

use super::lock;
use crate::model::{Command, CommandId, ProjectId};
use crate::net::TooSoon;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

/// A moment by both of this computer's clocks. The one that never goes back
/// stands still on macOS and Linux while the computer sleeps, so a limit of
/// a day would not be over the next morning. The time of day does go on
/// then, and its user can set it, back too: so whichever of the two says
/// that more time went by is right. No other computer sets either.
#[derive(Clone, Copy, Debug)]
pub(super) struct Moment {
    pub(super) at: Instant,
    pub(super) day: SystemTime,
}

impl Moment {
    pub(super) fn now() -> Self {
        Moment {
            at: Instant::now(),
            day: SystemTime::now(),
        }
    }

    pub(super) fn since(self, then: Moment) -> Duration {
        let awake = self.at.saturating_duration_since(then.at);
        let by_day = self.day.duration_since(then.day).unwrap_or_default();
        awake.max(by_day)
    }

    /// The one so long before it.
    pub(super) fn before(self, time: Duration) -> Self {
        Moment {
            at: self.at.checked_sub(time).unwrap_or(self.at),
            day: self.day.checked_sub(time).unwrap_or(self.day),
        }
    }
}

/// The latest actual start for each command on this computer.
#[derive(Default)]
pub struct Starts {
    /// Held from finding a command free until recording its run. Linking
    /// a project must not change the id between those two operations.
    pub(crate) gate: tokio::sync::Mutex<()>,
    times: Mutex<HashMap<ProjectId, HashMap<CommandId, Moment>>>,
}

impl Starts {
    /// Check before copying files or asking for approval, then again under
    /// the gate, which stays held until the start has been recorded.
    pub(crate) fn check(&self, project: ProjectId, c: &Command) -> Result<(), String> {
        let last = lock(&self.times)
            .get(&project)
            .and_then(|times| times.get(&c.id))
            .copied();
        ready(c, last, Moment::now())
    }

    /// Remember successful starts even if the user only sets a limit later.
    /// An invalid request or an attempt that failed to spawn counts for nothing.
    pub(super) fn record(&self, project: ProjectId, id: CommandId, at: Instant) {
        // It started a moment ago at most, which is the time of day still.
        let day = SystemTime::now();
        let started = Moment { at, day };
        lock(&self.times)
            .entry(project)
            .or_default()
            .insert(id, started);
    }

    /// The project matched on another computer keeps the same commands.
    /// A previous match may have used the new id earlier in this session.
    pub(crate) fn follow_link(&self, from: ProjectId, to: ProjectId) {
        let mut times = lock(&self.times);
        if let Some(moved) = times.remove(&from) {
            let here = times.entry(to).or_default();
            for (id, at) in moved {
                let last = here.entry(id).or_insert(at);
                if at.at > last.at {
                    *last = at;
                }
            }
        }
    }

    /// Count a scan once it starts, even if the folder turns out to be unreadable.
    pub(crate) fn scan(&self, project: ProjectId, c: &Command) -> Result<Instant, String> {
        let mut times = lock(&self.times);
        let starts = times.entry(project).or_default();
        let now = Moment::now();
        ready(c, starts.get(&c.id).copied(), now)?;
        starts.insert(c.id, now);
        Ok(now.at)
    }
}

fn ready(c: &Command, last: Option<Moment>, now: Moment) -> Result<(), String> {
    let (Some(minimum), Some(last)) = (c.minimum_s, last) else {
        return Ok(());
    };
    // Round the wait up, so the time we give really is long enough.
    let elapsed = now.since(last).as_secs();
    let wait = u64::from(minimum.get()).saturating_sub(elapsed);
    if wait > 0 {
        return Err(TooSoon::sent(&c.label, Duration::from_secs(wait)));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::testing::{command, id};
    use std::num::NonZeroU32;

    #[test]
    fn rate_limits_apply_to_one_project_and_one_command_and_expire() {
        let starts = Starts::default();
        let mut c = command(1, "Check", "echo done");
        starts.record(id(2), c.id, Instant::now());
        assert!(starts.check(id(2), &c).is_ok());
        c.minimum_s = NonZeroU32::new(60);
        let why = starts.check(id(2), &c).unwrap_err();
        assert!(
            why.contains("Check") && why.contains("Try again in"),
            "{why}"
        );
        assert!(starts.check(id(3), &c).is_ok());
        assert!(
            starts
                .check(
                    id(2),
                    &Command {
                        id: id(4),
                        ..c.clone()
                    }
                )
                .is_ok()
        );
        let start = Moment::now();
        let after = |awake: u64, by_day: i64| Moment {
            at: start.at + Duration::from_millis(awake),
            day: match by_day < 0 {
                true => start.day - Duration::from_millis(by_day.unsigned_abs()),
                false => start.day + Duration::from_millis(by_day.unsigned_abs()),
            },
        };
        let early = ready(&c, Some(start), after(59_999, 59_999));
        assert!(early.unwrap_err().ends_with("Try again in 1s."));
        assert!(ready(&c, Some(start), after(60_000, 60_000)).is_ok());
    }

    /// The clock that never goes back stands still on macOS and Linux
    /// while the computer sleeps, and the time of day can be set back.
    #[test]
    fn a_limit_is_over_once_either_clock_says_so() {
        let mut c = command(1, "Back up", "echo done");
        c.minimum_s = NonZeroU32::new(3600);
        let start = Moment::now();
        let hour = Duration::from_secs(3600);
        // Asleep for an hour, ten seconds after the start.
        let woke = Moment {
            at: start.at + Duration::from_secs(10),
            day: start.day + hour,
        };
        assert_eq!(ready(&c, Some(start), woke), Ok(()));
        // The time of day was set back a day meanwhile.
        let set_back = Moment {
            at: start.at + hour,
            day: start.day - 24 * hour,
        };
        assert_eq!(ready(&c, Some(start), set_back), Ok(()));
        let soon = Moment {
            at: start.at + Duration::from_secs(10),
            day: start.day + Duration::from_secs(20),
        };
        let why = ready(&c, Some(start), soon).unwrap_err();
        assert!(why.ends_with("Try again in 59m40s."), "{why}");
    }
}
