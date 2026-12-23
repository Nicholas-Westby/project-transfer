//! A command's run as the window shows it: what it printed and how it
//! stands, here or on another computer.

use super::RunClock;
use crate::net::{Printed, RunEvent};

/// Output lines kept per command; the oldest go first.
pub const OUTPUT_CAP: usize = 2000;

#[derive(Clone, Debug, PartialEq)]
pub struct CommandRun {
    /// Stable across snapshots, even if two runs print the same lines between frames.
    pub id: uuid::Uuid,
    pub lines: Vec<OutputLine>,
    pub input: Option<crate::commands::Replies>,
    pub status: RunStatus,
    /// The paired computer this one runs the command for, when it does.
    pub asked_by: Option<String>,
    /// Asked of another computer that hasn't started it yet: an earlier
    /// run of the command may be under way there.
    pub waiting: bool,
    /// The bytes of the files that go with it sent so far, of all of them,
    /// while they are on their way.
    pub sending: Option<(u64, u64)>,
    /// What a chain is at: the step it runs, and which time that is.
    pub at: Option<String>,
    /// How long it has gone on, or took.
    pub clock: RunClock,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OutputLine {
    pub stderr: bool,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RunStatus {
    Running,
    /// None when the process was stopped by a signal.
    Exited(Option<i32>),
    Failed(String),
}

impl CommandRun {
    /// A run with nothing printed yet.
    pub fn started(asked_by: Option<String>) -> CommandRun {
        CommandRun {
            id: uuid::Uuid::new_v4(),
            lines: Vec::new(),
            status: RunStatus::Running,
            asked_by,
            input: None,
            waiting: false,
            sending: None,
            at: None,
            clock: RunClock::default(),
        }
    }

    /// A run here whose `total` bytes of files are being copied in.
    pub fn copying(total: u64) -> CommandRun {
        CommandRun {
            sending: Some((0, total)),
            ..CommandRun::started(None)
        }
    }

    /// A run asked of another computer, which starts it when it can.
    pub fn asked() -> CommandRun {
        CommandRun {
            waiting: true,
            ..CommandRun::started(None)
        }
    }

    /// Takes in what a run on another computer says of itself.
    pub fn told(&mut self, event: RunEvent) {
        self.clock.told(&event);
        match event {
            RunEvent::Asked | RunEvent::Step(_) => {}
            RunEvent::Sending { done, total } => self.sending = Some((done, total)),
            RunEvent::Started => (self.waiting, self.sending) = (false, None),
            RunEvent::At { at, .. } => self.at = Some(at),
            RunEvent::Printed(Printed { stderr, text, .. }) => {
                // Only a command that started prints.
                (self.waiting, self.sending) = (false, None);
                self.push(OutputLine { stderr, text });
            }
        }
    }

    pub fn push(&mut self, line: OutputLine) {
        self.lines.push(line);
        if self.lines.len() > OUTPUT_CAP {
            let extra = self.lines.len() - OUTPUT_CAP;
            self.lines.drain(..extra);
        }
    }
}
