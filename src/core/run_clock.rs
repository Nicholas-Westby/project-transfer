//! How long a run has gone on, by this computer's monotonic clock.
//! Whatever shows the run shares its one clock, so the status line, the
//! history and a program's answer all say the same.

use super::lock;
use crate::net::RunEvent;
use crate::transfer::Stage;
use crate::units::run_time;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Counts the run alone: from when the command starts to when it ends, and
/// not while a chain waits for someone's approval, for another run to end
/// or for files to be copied.
#[derive(Clone, Debug, Default)]
pub struct RunClock(Arc<Mutex<Time>>);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Time {
    /// The run waits its turn, for approval or for its files.
    #[default]
    NotStarted,
    /// It waits for someone on the other computer to approve it, for all
    /// this one knows.
    Unapproved,
    Counting {
        /// Counted before it last stood still.
        before: Duration,
        since: Instant,
    },
    Still(Duration),
    /// The run ended after this long.
    Took(Duration),
}

impl Time {
    fn read(self) -> Option<Duration> {
        match self {
            Time::NotStarted | Time::Unapproved => None,
            Time::Counting { before, since } => Some(before + since.elapsed()),
            Time::Still(time) | Time::Took(time) => Some(time),
        }
    }
}

/// How long a run took, to stand behind how it ended: " in 5s920ms" and
/// " after 5s920ms". Nothing for one that never started.
pub(super) fn timed(took: Option<Duration>) -> [String; 2] {
    let time = took.map(run_time);
    ["in", "after"].map(|how| match &time {
        Some(time) => format!(" {how} {time}"),
        None => String::new(),
    })
}

/// By what they say: two runs with the same time are told apart by the
/// rest of them.
impl PartialEq for RunClock {
    fn eq(&self, other: &Self) -> bool {
        // In two statements, each of which lets go of its lock: a clock
        // compared with itself would otherwise wait for itself.
        let ours = *lock(&self.0);
        let theirs = *lock(&other.0);
        ours == theirs
    }
}

impl RunClock {
    /// One that stands at `time`, as for a run that ended.
    pub fn at(time: Duration) -> RunClock {
        RunClock(Arc::new(Mutex::new(Time::Took(time))))
    }

    /// The run starts. Said again, it changes nothing.
    pub fn start(&self) {
        self.start_at(Instant::now());
    }

    pub(super) fn start_at(&self, since: Instant) {
        let mut time = lock(&self.0);
        if matches!(*time, Time::NotStarted | Time::Unapproved) {
            let before = Duration::ZERO;
            *time = Time::Counting { before, since };
        }
    }

    /// Takes in how far a transfer or a compare came, which starts once
    /// nobody has to approve it any more.
    pub(super) fn reached(&self, stage: Stage) {
        match stage {
            Stage::Asked => {
                let mut time = lock(&self.0);
                if *time == Time::NotStarted {
                    *time = Time::Unapproved;
                }
            }
            Stage::Cleared => self.start(),
        }
    }

    /// Whether nobody on the other computer had approved it when it was
    /// last heard of.
    pub(super) fn unapproved(&self) -> bool {
        *lock(&self.0) == Time::Unapproved
    }

    /// Takes in what a run on another computer says of itself.
    pub(super) fn told(&self, event: &RunEvent) {
        match event {
            RunEvent::Started | RunEvent::Printed(_) => self.start(),
            // That computer knows how long it waited in between.
            RunEvent::At {
                ran: Some(ran),
                still,
                ..
            } => {
                let mut time = lock(&self.0);
                if !matches!(*time, Time::Took(_)) {
                    let (before, since) = (*ran, Instant::now());
                    *time = match still {
                        true => Time::Still(before),
                        false => Time::Counting { before, since },
                    };
                }
            }
            RunEvent::At { ran: None, .. } => self.start(),
            RunEvent::Asked | RunEvent::Sending { .. } | RunEvent::Step(_) => {}
        }
    }

    /// Stands still for as long as what this gives back is kept.
    pub(super) fn hold(&self) -> Held<'_> {
        let mut time = lock(&self.0);
        if let Time::Counting { before, since } = *time {
            *time = Time::Still(before + since.elapsed());
        }
        Held(self)
    }

    /// The run ended: after `took`, where whoever ran it said so, and
    /// after what this counted where not. A run that never started took no
    /// time to tell of.
    pub(super) fn end(&self, took: Option<Duration>) -> Option<Duration> {
        let mut time = lock(&self.0);
        if let Some(took) = took.or(time.read()) {
            *time = Time::Took(took);
        }
        time.read()
    }

    /// Whether the run waits for something that is no time of its own.
    pub(super) fn still(&self) -> bool {
        matches!(*lock(&self.0), Time::Still(_))
    }

    /// How long it has gone on. None before it started.
    pub fn read(&self) -> Option<Duration> {
        lock(&self.0).read()
    }

    /// How soon it shows another second. None while it stands still.
    pub fn next_second(&self) -> Option<Duration> {
        let time = *lock(&self.0);
        match time {
            Time::Counting { .. } => {
                let past = time.read()?.subsec_nanos();
                Some(Duration::from_secs(1) - Duration::from_nanos(past.into()))
            }
            _ => None,
        }
    }
}

/// A clock that stands still until this is dropped.
pub(super) struct Held<'a>(&'a RunClock);

impl Held<'_> {
    /// Ends the wait as of `since`, when the step it was for started. That
    /// step counts from then too, and is part of what this counts.
    pub(super) fn until(self, since: Instant) {
        self.go_on(since);
    }

    fn go_on(&self, since: Instant) {
        let mut time = lock(&self.0.0);
        if let Time::Still(before) = *time {
            *time = Time::Counting { before, since };
        }
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.go_on(Instant::now());
    }
}

#[cfg(test)]
#[path = "run_clock_tests.rs"]
mod tests;
