//! A run's place in the history for as long as it goes on: what it prints
//! goes there, and in the end how it went.

use super::{Outcome, OutputLine, PastRun, RunClock, RunStatus, StateHandle};
use crate::net::RunEvent;
use uuid::Uuid;

impl PastRun {
    /// Keeps it in the history from now on, with the time that `clock`
    /// counts.
    pub(super) fn track(mut self, ui: &StateHandle, clock: &RunClock) -> Tracking {
        self.clock = clock.clone();
        let id = self.id;
        ui.update(|s| s.history.start(self));
        Tracking {
            ui: ui.clone(),
            id,
            clock: clock.clone(),
            outcome: Outcome::Stopped,
        }
    }

    /// The same for a run that starts as it is asked for.
    pub(super) fn track_now(self, ui: &StateHandle) -> Tracking {
        let clock = RunClock::default();
        clock.start();
        self.track(ui, &clock)
    }
}

/// Dropping a request on timeout or disconnect still closes its own entry,
/// even if another run has since taken the same output panel.
pub(super) struct Tracking {
    ui: StateHandle,
    id: Uuid,
    clock: RunClock,
    outcome: Outcome,
}

impl Tracking {
    pub(super) fn id(&self) -> Uuid {
        self.id
    }

    pub(super) fn clock(&self) -> &RunClock {
        &self.clock
    }

    pub(super) fn print(&self, stderr: bool, text: impl Into<String>) {
        let line = OutputLine::new(stderr, text);
        self.ui.update(|s| s.history.print(self.id, &line, false));
    }

    /// Keeps what a run on another computer printed.
    pub(super) fn told(&self, event: &RunEvent) {
        if let RunEvent::Printed(p) = event {
            self.print(p.stderr, p.text.as_str());
        }
    }

    pub fn finish(mut self, outcome: Outcome) {
        self.outcome = outcome;
    }

    /// The same for a transfer, which prints nothing of its own: `text`
    /// is what the window says of its end.
    pub(super) fn said(self, outcome: Outcome, text: impl Into<String>) {
        self.print(outcome != Outcome::Completed, text);
        self.finish(outcome);
    }

    /// The same by how the run stands. Why it failed ends its output, as
    /// the entry itself says only that it did.
    pub(super) fn ended(self, status: &RunStatus) {
        if let RunStatus::Failed(why) = status {
            self.print(true, why.as_str());
        }
        self.finish(status.into());
    }
}

impl Drop for Tracking {
    fn drop(&mut self) {
        // Does nothing where the run said itself how long it took.
        self.clock.end(None);
        self.ui.update(|s| s.history.finish(self.id, self.outcome));
    }
}
