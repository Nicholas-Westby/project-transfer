//! When to go by what changed: once files were left alone for a moment, so
//! that a program is done saving, and soon enough that someone who goes on
//! typing sees it arrive all the while.

use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct Debounce {
    quiet: Duration,
    most: Duration,
    /// The first change that waits, and the last.
    waits: Option<(Instant, Instant)>,
}

impl Debounce {
    pub fn new(quiet: Duration, most: Duration) -> Debounce {
        Debounce {
            quiet,
            most,
            waits: None,
        }
    }

    pub fn noted(&mut self, now: Instant) {
        let first = self.waits.map_or(now, |(first, _)| first);
        self.waits = Some((first, now));
    }

    pub fn due(&self) -> Option<Instant> {
        let (first, last) = self.waits?;
        Some((last + self.quiet).min(first + self.most))
    }

    pub fn clear(&mut self) {
        self.waits = None;
    }
}
