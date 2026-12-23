//! What a run printed, as the run history keeps it: the end of a long
//! output, and nothing of the oldest runs once all of it together takes too
//! much. So neither a command that never stops printing nor a long session
//! fills this computer's memory.

use super::state::{OUTPUT_CAP, OutputLine};
use std::collections::VecDeque;
use std::sync::Arc;

/// The most that one run keeps, of `OUTPUT_CAP` lines at most.
pub(super) const PER_RUN: usize = 1024 * 1024;
/// The most that all of them keep.
pub(super) const TOTAL: usize = 16 * 1024 * 1024;
/// What a line takes besides its text, so that many short ones count too.
const LINE: usize = 64;

/// The lines a run printed, oldest first, shared with its output panel and
/// with the frames that draw them.
#[derive(Clone, Default)]
pub struct RunOutput {
    lines: VecDeque<Arc<OutputLine>>,
    bytes: usize,
    cut: bool,
}

impl RunOutput {
    pub fn lines(&self) -> impl Iterator<Item = &OutputLine> {
        self.lines.iter().map(Arc::as_ref)
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Whether some of what it printed is gone: the start of it, or all.
    pub fn cut(&self) -> bool {
        self.cut
    }

    /// What the lines take, about.
    pub(super) fn bytes(&self) -> usize {
        self.bytes
    }

    /// Adds `line`, which goes on in the last one when it is `continued`.
    pub(super) fn print(&mut self, line: &Arc<OutputLine>, continued: bool) {
        self.bytes += line.text.len();
        if !continued || !self.lines.back_mut().is_some_and(|last| last.join(line)) {
            self.lines.push_back(line.clone());
            self.bytes += LINE;
        }
        while self.lines.len() > OUTPUT_CAP || self.bytes > PER_RUN {
            let Some(first) = self.lines.pop_front() else {
                break;
            };
            self.bytes -= first.text.len() + LINE;
            self.cut = true;
        }
    }

    /// Lets go of all of it, to make room.
    pub(super) fn empty(&mut self) {
        *self = RunOutput {
            cut: true,
            ..RunOutput::default()
        };
    }
}
