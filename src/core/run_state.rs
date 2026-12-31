//! A command's run as the window shows it: what it printed and how it
//! stands, here or on another computer.

use super::RunClock;
use crate::commands::MAX_LINE;
use crate::net::{Printed, RunEvent};
use std::sync::Arc;

/// Output lines kept per command; the oldest go first.
pub const OUTPUT_CAP: usize = 2000;

#[derive(Clone, Debug, PartialEq)]
pub struct CommandRun {
    /// Stable across snapshots, even if two runs print the same lines between frames.
    pub id: uuid::Uuid,
    /// Shared with the history and with every frame that draws them.
    pub lines: Vec<Arc<OutputLine>>,
    pub input: Option<crate::commands::Replies>,
    pub status: RunStatus,
    /// The paired computer this one runs the command for, when it does.
    pub asked_by: Option<String>,
    /// A program on this computer asked for it, and nobody in the window.
    pub by_program: bool,
    /// Asked of another computer that hasn't started it yet: an earlier
    /// run of the command may be under way there.
    pub waiting: bool,
    /// That computer's user approves each run of it before it starts.
    pub gated: bool,
    /// The bytes of the files that go with it sent so far, of all of them,
    /// while they are on their way.
    pub sending: Option<(u64, u64)>,
    /// What a chain is at: the step it runs, and which time that is.
    pub at: Option<String>,
    /// How a continuous push or pull stands.
    pub state: Option<HowOn>,
    /// How long it has gone on, or took.
    pub clock: RunClock,
}

/// How a run stands that goes on until it is stopped, and exits with no
/// code: a continuous push or pull.
#[derive(Clone, Debug, PartialEq)]
pub struct HowOn {
    /// "On · 14 pushes", and in the end when it stopped and why.
    pub words: String,
    /// They tell of something in its way.
    pub look: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OutputLine {
    pub stderr: bool,
    pub text: String,
}

impl OutputLine {
    pub fn new(stderr: bool, text: impl Into<String>) -> Arc<OutputLine> {
        let text = text.into();
        Arc::new(OutputLine { stderr, text })
    }

    /// Adds `more` to this line, unless it is of the other output or makes
    /// the line too long. Whoever else has the line keeps it as it was.
    pub(super) fn join(self: &mut Arc<Self>, more: &OutputLine) -> bool {
        let joins = self.stderr == more.stderr && self.text.len() + more.text.len() <= MAX_LINE;
        if joins {
            Arc::make_mut(self).text.push_str(&more.text);
        }
        joins
    }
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
            by_program: false,
            input: None,
            waiting: false,
            gated: false,
            sending: None,
            at: None,
            state: None,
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
                self.push(OutputLine::new(stderr, text));
            }
        }
    }

    /// Adds what a command here printed, which goes on in the last line
    /// when it is `continued`.
    pub(super) fn print(&mut self, line: &Arc<OutputLine>, continued: bool) {
        if !continued || !self.lines.last_mut().is_some_and(|last| last.join(line)) {
            self.push(line.clone());
        }
    }

    pub fn push(&mut self, line: Arc<OutputLine>) {
        self.lines.push(line);
        if self.lines.len() > OUTPUT_CAP {
            let extra = self.lines.len() - OUTPUT_CAP;
            self.lines.drain(..extra);
        }
    }
}
