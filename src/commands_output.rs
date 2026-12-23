//! What a command says while it runs, and who hears it.

use crate::protocol::StepRun;
use std::sync::mpsc::{Sender, SyncSender};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub enum CommandOutput {
    /// A line, or a piece of one too long to hand on whole. `open` when
    /// no line end followed the text: the line goes on in the next piece,
    /// or the output ended without one.
    Line {
        stderr: bool,
        text: String,
        open: bool,
    },
    /// What a chain of commands is at now, and how long it has run. `still`
    /// while it waits for something that is no time of its own. No command
    /// says this, or the next.
    At {
        at: String,
        ran: Option<Duration>,
        still: bool,
    },
    /// How a step of a chain went, and the line that says so.
    Step {
        stderr: bool,
        text: String,
        run: StepRun,
    },
    /// `code` is None when Stop or a signal ended the process. `took`
    /// counts from its start until its output closed.
    Exited {
        code: Option<i32>,
        took: Duration,
    },
    Failed(String),
}

/// Where a command's output goes.
pub trait Sink: Clone + Send + 'static {
    /// False once nobody reads it any more.
    fn put(&self, out: CommandOutput) -> bool;
}

impl Sink for Sender<CommandOutput> {
    fn put(&self, out: CommandOutput) -> bool {
        self.send(out).is_ok()
    }
}

/// Holds the command back while its reader falls behind: it waits to
/// print, as it would at a full pipe, and nothing piles up here.
impl Sink for SyncSender<CommandOutput> {
    fn put(&self, out: CommandOutput) -> bool {
        self.send(out).is_ok()
    }
}
