//! Cuts what a command prints into lines, and a line too long to hand on
//! whole into pieces. Each piece says whether its line went on after it,
//! so whoever wants the output as it was printed can put it together.

use super::{CommandOutput, MAX_LINE, Sink, interactive};
use std::io::BufReader;
use std::io::{BufRead, Read};

/// Some text a command printed. `open` when no line end followed it: its
/// line goes on in the next piece, or the output ended without one.
#[derive(Debug, PartialEq)]
pub(super) struct Piece {
    pub(super) text: String,
    pub(super) open: bool,
}

pub(super) struct Pieces<R> {
    from: R,
    buf: Vec<u8>,
    /// Kept from a piece that was cut, for the next one.
    held: Vec<u8>,
}

impl<R: BufRead> Pieces<R> {
    pub(super) fn new(from: R) -> Pieces<R> {
        Pieces {
            from,
            buf: Vec::new(),
            held: Vec::new(),
        }
    }

    /// None at the end of the output. A read that fails ends it too.
    pub(super) fn next(&mut self) -> Option<Piece> {
        self.buf.clear();
        self.buf.append(&mut self.held);
        let room = (MAX_LINE - self.buf.len()) as u64;
        // Bytes, not text: stopping at bad UTF-8 would drop the pipe and
        // give the command a broken-pipe error mid-run.
        let _ = (&mut self.from).take(room).read_until(b'\n', &mut self.buf);
        if self.buf.is_empty() {
            return None;
        }
        let after = match self.buf.last() {
            Some(b'\n') => After::LineEnd,
            _ if self.buf.len() < MAX_LINE => After::Nothing,
            _ => self.after_cut(),
        };
        match after {
            After::More { cr } => {
                let settled = self.buf.len() - unsettled(&self.buf);
                self.held.extend(self.buf.drain(settled..));
                if cr {
                    self.held.push(b'\r');
                }
            }
            // The line's end, or what a line end may have left at the
            // very end of the output.
            After::LineEnd | After::Nothing => {
                while matches!(self.buf.last(), Some(b'\n' | b'\r')) {
                    self.buf.pop();
                }
            }
        }
        let ended = matches!(after, After::LineEnd);
        if !ended && self.buf.is_empty() {
            return None;
        }
        Some(Piece {
            text: String::from_utf8_lossy(&self.buf).into_owned(),
            open: !ended,
        })
    }

    /// What follows a full piece, taking the line end if one does. Looked
    /// at before the piece goes on: a line end handed on as a piece of
    /// its own would show as an empty line.
    fn after_cut(&mut self) -> After {
        let mut cr = false;
        loop {
            let next = self.from.fill_buf().ok().and_then(|b| b.first().copied());
            match next {
                Some(b'\n') => {
                    self.from.consume(1);
                    return After::LineEnd;
                }
                // Half of a line end, the last of the output, or text:
                // the next byte says.
                Some(b'\r') if !cr => {
                    self.from.consume(1);
                    cr = true;
                }
                Some(_) => return After::More { cr },
                None => return After::Nothing,
            }
        }
    }
}

/// What comes after a piece.
enum After {
    /// A line end, which was taken.
    LineEnd,
    /// The end of the output.
    Nothing,
    /// More of its line, after a carriage return that was taken if `cr`.
    More { cr: bool },
}

/// How many bytes at the end of a piece only the bytes to come can
/// settle, and so go to the next piece: the start of a character, or
/// carriage returns, which are text unless a line end or the end of the
/// output follows them.
pub(super) fn unsettled(buf: &[u8]) -> usize {
    let crs = buf.iter().rev().take_while(|b| **b == b'\r').count();
    match crs {
        0 => unfinished(buf),
        // Nothing but carriage returns: handed on as they are, or no
        // piece would ever be.
        all if all == buf.len() => 0,
        some => some,
    }
}

/// How many bytes at the end of `buf` start a character whose rest is
/// still to come.
fn unfinished(buf: &[u8]) -> usize {
    // A character is at most four bytes, so one cut short started among
    // the last three.
    for back in 1..=buf.len().min(3) {
        let b = buf[buf.len() - back];
        let needs = match b {
            0x80..=0xBF => continue,
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF7 => 4,
            _ => 1,
        };
        return if needs > back { back } else { 0 };
    }
    0
}

pub(super) fn pump(
    r: impl Read + Send + 'static,
    stderr: bool,
    out: impl Sink,
    local: bool,
) -> std::thread::JoinHandle<()> {
    if local {
        return interactive::pump(r, stderr, out);
    }
    std::thread::spawn(move || {
        let mut pieces = Pieces::new(BufReader::new(r));
        while let Some(Piece { text, open }) = pieces.next() {
            if !out.put(CommandOutput::Line { stderr, text, open }) {
                break;
            }
        }
    })
}

#[cfg(test)]
#[path = "commands_pieces_tests.rs"]
mod tests;
