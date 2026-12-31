//! What a run on another computer told of itself, kept for the program
//! that asked for it, as far as there is room.

use super::brief::last_from;
use crate::net::{Printed, RunEvent};
use crate::protocol::StepRun;
use serde_json::Value;

/// The most output one answer carries. A command that prints more keeps
/// running; the rest is dropped and the answer says so.
pub const OUTPUT_ROOM: usize = 8 * 1024 * 1024;
/// The most runs of a chain's steps one answer lists, dropped and said to
/// be as output is.
pub const STEP_ROOM: usize = 2000;

/// How far a run got on the other computer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reached {
    /// That computer doesn't have the request yet.
    Nothing,
    /// It has the request, and the command waits to start.
    Asked,
    /// The files that go with the run are on their way: `done` of `total`
    /// bytes, all of them once `done` is `total`.
    Sending {
        done: u64,
        total: u64,
    },
    Started,
}

/// What a run told of itself: how far it got, and what the command
/// printed as far as there was room for it.
pub struct Collected {
    pub stdout: String,
    pub stderr: String,
    pub truncated: bool,
    pub reached: Reached,
    /// The files sent with the run, for a command that takes files.
    pub sent: Option<Value>,
    /// How the steps of a chain went, each time one ran. None until the
    /// other computer tells a time: an older version never does.
    pub steps: Option<Vec<StepRun>>,
    /// There were more of those than an answer lists.
    pub(super) more_steps: bool,
    room: usize,
    /// All the room there was.
    whole: usize,
    /// How many lines of each stream its program wants, from the end.
    last: Option<usize>,
    /// How many lines that left out so far.
    pub(super) left_out: u64,
    /// Even of the last lines there were more than there is room for.
    too_long: bool,
}

impl Collected {
    pub fn with_room(bytes: usize) -> Collected {
        Collected {
            stdout: String::new(),
            stderr: String::new(),
            truncated: false,
            reached: Reached::Nothing,
            sent: None,
            steps: None,
            more_steps: false,
            room: bytes,
            whole: bytes,
            last: None,
            left_out: 0,
            too_long: false,
        }
    }

    /// The same for a program that wants the `last` lines alone, where it
    /// says how many: the end of a long output then stays, not its start.
    pub fn keeping(self, last: Option<usize>) -> Collected {
        Collected { last, ..self }
    }

    /// Whether the command told more than an answer has room for.
    pub(super) fn is_cut(&self) -> bool {
        self.truncated || self.too_long || self.more_steps
    }

    /// Drops what comes before the `last` lines of each stream, and of
    /// longer ones all but their end, so that half of the room is free.
    fn forget(&mut self, last: usize) {
        for text in [&mut self.stdout, &mut self.stderr] {
            let mut from = last_from(text, last);
            let most = self.whole / 4;
            if text.len() - from > most {
                self.too_long = true;
                let near = text.ceil_char_boundary(text.len() - most);
                let end = text[near..].find('\n');
                from = end.map_or(text.len(), |at| near + at + 1);
            }
            self.left_out += text[..from].matches('\n').count() as u64;
            self.room += from;
            text.drain(..from);
        }
    }

    pub fn told(&mut self, event: RunEvent) {
        match event {
            RunEvent::Asked => self.reached = Reached::Asked,
            RunEvent::Sending { done, total } => self.reached = Reached::Sending { done, total },
            RunEvent::Started => self.reached = Reached::Started,
            // The steps of a chain are in what it prints too.
            RunEvent::At { ran, .. } => {
                self.reached = Reached::Started;
                if ran.is_some() {
                    self.steps.get_or_insert_default();
                }
            }
            RunEvent::Step(step) => {
                let steps = self.steps.get_or_insert_default();
                match steps.len() < STEP_ROOM {
                    true => steps.push(step),
                    false => self.more_steps = true,
                }
            }
            RunEvent::Printed(piece) => {
                // Only a command that started prints.
                self.reached = Reached::Started;
                self.push(piece);
            }
        }
    }

    /// Adds a piece as it was printed: pieces of one line end up in one
    /// line again, and a line end goes only where the command printed one.
    pub fn push(&mut self, piece: Printed) {
        let needs = piece.text.len() + usize::from(!piece.open);
        if let Some(last) = self.last
            && needs > self.room
        {
            self.forget(last);
        }
        // Nothing after the first piece dropped: output with a hole in it
        // would read as if it were whole.
        if self.truncated || needs > self.room {
            self.truncated = true;
            return;
        }
        self.room -= needs;
        let to = match piece.stderr {
            true => &mut self.stderr,
            false => &mut self.stdout,
        };
        to.push_str(&piece.text);
        if !piece.open {
            to.push('\n');
        }
    }
}

#[cfg(test)]
#[path = "collected_tests.rs"]
mod tests;
