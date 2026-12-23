//! Takes in what a command prints as it prints it, for a reader that may be
//! slower than the command, such as another computer.
//!
//! A command has a pipe for its output and one for its errors, and only the
//! moment each is read says which came first. Left in their pipes until the
//! reader has time, the two would lose their order.

use super::{CommandOutput, Sink};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

/// How many bytes may wait here. Past that the command waits to print, so a
/// slow reader costs no more memory than this. Not much more than that reader
/// takes in the moment it still has once the command is stopped.
const ROOM: usize = 512 * 1024;

/// A place for what a command prints, and where its reader takes it from.
pub fn ahead() -> (Ahead, Waiting) {
    let (to, from) = channel();
    let room = Arc::new(Room {
        taken: Mutex::new(Some(0)),
        freed: Condvar::new(),
    });
    let ahead = Ahead {
        to,
        room: room.clone(),
    };
    (ahead, Waiting { from, room })
}

struct Room {
    /// None once nobody reads any more.
    taken: Mutex<Option<usize>>,
    freed: Condvar,
}

#[derive(Clone)]
pub struct Ahead {
    to: Sender<CommandOutput>,
    room: Arc<Room>,
}

impl Sink for Ahead {
    fn put(&self, out: CommandOutput) -> bool {
        let size = size(&out);
        let taken = self.room.taken.lock();
        let taken = taken.unwrap_or_else(PoisonError::into_inner);
        let full = |t: &mut Option<usize>| t.is_some_and(|t| t + size > ROOM);
        let taken = self.room.freed.wait_while(taken, full);
        let mut taken = taken.unwrap_or_else(PoisonError::into_inner);
        let Some(bytes) = &mut *taken else {
            return false;
        };
        *bytes += size;
        self.to.send(out).is_ok()
    }
}

/// What a command printed and nobody has read yet, in order.
pub struct Waiting {
    from: Receiver<CommandOutput>,
    room: Arc<Room>,
}

impl Waiting {
    fn free(&self, taken: impl FnOnce(usize) -> Option<usize>) {
        let now = self.room.taken.lock();
        let mut now = now.unwrap_or_else(PoisonError::into_inner);
        *now = now.and_then(taken);
        self.room.freed.notify_all();
    }
}

impl Iterator for Waiting {
    type Item = CommandOutput;

    fn next(&mut self) -> Option<CommandOutput> {
        let out = self.from.recv().ok()?;
        self.free(|taken| Some(taken - size(&out)));
        Some(out)
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.free(|_| None);
    }
}

/// With what it takes up beside its text, or a great many empty lines would
/// count as nothing.
fn size(out: &CommandOutput) -> usize {
    let text = match out {
        CommandOutput::Line { text, .. } => text.len(),
        _ => 0,
    };
    size_of::<CommandOutput>() + text
}

/// How many lines with a text of `len` bytes may wait.
#[cfg(test)]
pub(super) fn room_for(len: usize) -> usize {
    ROOM / (size_of::<CommandOutput>() + len)
}

#[cfg(test)]
#[path = "commands_ahead_tests.rs"]
mod tests;
