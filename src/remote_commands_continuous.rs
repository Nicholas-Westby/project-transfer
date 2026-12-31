//! Continuous push and Continuous pull keep one project's files going one
//! way between this computer and one other as they change
//! (`core::continuous`). They are this computer's own, as Backup is: only
//! its user starts one, so no grant goes with it, no other computer is told
//! of it, and none of its settings travels.

use crate::model::{Command, Direction, InstanceId};
use std::time::Duration;

/// What `RemoteRuns::builtin` calls them.
pub const CONTINUOUS_PUSH: &str = "continuous_push";
pub const CONTINUOUS_PUSH_LABEL: &str = "Continuous push";
pub const CONTINUOUS_PULL: &str = "continuous_pull";
pub const CONTINUOUS_PULL_LABEL: &str = "Continuous pull";

/// What such a command is set to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Continuous {
    pub direction: Direction,
    /// The computer it works with. None once that one is no longer paired,
    /// until its user chooses another.
    pub with: Option<InstanceId>,
    pub stops: Stops,
}

/// When one that is on ends by itself. One that is overlooked would go on
/// all day, so it does unless its user says otherwise.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stops {
    /// After so many minutes in which nothing changed.
    Idle(u32),
    #[default]
    IdleHour,
    /// Only when its user stops it.
    Never,
}

impl Stops {
    /// The choices, in the order the sheet lists them.
    pub const ALL: [Stops; 4] = [
        Stops::Idle(15),
        Stops::IdleHour,
        Stops::Idle(4 * 60),
        Stops::Never,
    ];

    pub fn after(self) -> Option<Duration> {
        let minutes = match self {
            Stops::Idle(n) => n,
            Stops::IdleHour => 60,
            Stops::Never => return None,
        };
        Some(Duration::from_secs(u64::from(minutes) * 60))
    }

    /// As `RemoteRuns::stops_after` has it: nothing for what goes unless
    /// chosen, 0 for never.
    fn saved(self) -> Option<u32> {
        match self {
            Stops::Idle(n) => Some(n),
            Stops::IdleHour => None,
            Stops::Never => Some(0),
        }
    }

    fn read(saved: Option<u32>) -> Stops {
        match saved {
            None | Some(60) => Stops::IdleHour,
            Some(0) => Stops::Never,
            Some(n) => Stops::Idle(n),
        }
    }

    /// "1 hour". None for one that goes on until it is stopped.
    pub fn time(self) -> Option<String> {
        self.after().map(quiet_time)
    }
}

/// How long nothing changed or may change: "15 minutes", "1 hour".
pub fn quiet_time(time: Duration) -> String {
    match time.as_secs() / 60 {
        1 => "1 minute".into(),
        60 => "1 hour".into(),
        n if n > 0 && n % 60 == 0 => format!("{} hours", n / 60),
        n => format!("{n} minutes"),
    }
}

impl Continuous {
    pub fn of(c: &Command) -> Option<Continuous> {
        let r = c.remote.as_ref()?;
        Some(Continuous {
            direction: way(r.builtin.as_deref()?)?,
            with: r.with,
            stops: Stops::read(r.stops_after),
        })
    }

    pub fn kind(self) -> &'static str {
        match self.direction {
            Direction::Push => CONTINUOUS_PUSH,
            Direction::Pull => CONTINUOUS_PULL,
        }
    }

    pub fn label(self) -> &'static str {
        label(self.direction)
    }

    /// A new command that does this.
    pub fn command(self, now_ms: i64) -> Command {
        let mut c = super::built_in::built_in_command(&[], now_ms, self.kind(), self.label());
        self.set(&mut c);
        c
    }

    /// Changes who `c` works with and when it stops. What it is stays.
    pub fn set(self, c: &mut Command) {
        if let Some(r) = &mut c.remote {
            r.with = self.with;
            r.stops_after = self.stops.saved();
        }
    }
}

pub fn label(direction: Direction) -> &'static str {
    match direction {
        Direction::Push => CONTINUOUS_PUSH_LABEL,
        Direction::Pull => CONTINUOUS_PULL_LABEL,
    }
}

fn way(kind: &str) -> Option<Direction> {
    match kind {
        CONTINUOUS_PUSH => Some(Direction::Push),
        CONTINUOUS_PULL => Some(Direction::Pull),
        _ => None,
    }
}

/// Whether `c` is for this computer's user alone, whatever a file says of
/// it: Backup and Restore, and these.
pub fn only_here(c: &Command) -> bool {
    crate::backup::Operation::of(c).is_some() || Continuous::of(c).is_some()
}
