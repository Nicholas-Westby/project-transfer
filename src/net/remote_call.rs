//! The asking side of `RunRemote` on the wire: sends the request and any
//! files that go with it, then reads what the command prints until it
//! ends. The other computer is paired, which doesn't make it trusted with
//! this computer's memory, so nothing it sends is kept beyond what a
//! command's line can be.

use super::client::Connection;
use super::fault::{hung_up, lost, on_peer};
use super::gate::refused;
use crate::commands::MAX_LINE;
use crate::proposals::tidy;
use crate::protocol::{
    FILES_END, Request, Response, RunOf, SentFile, StepRun, TooLong, read_msg_limited,
};
use crate::run_files::{self, Local};
use anyhow::{anyhow, bail};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tracing::info;

/// How much of a file is read and sent at a time.
const CHUNK: usize = 256 * 1024;
/// How often sending files says how far it got.
const TELL_EVERY: Duration = Duration::from_millis(100);

/// The longest a line's text gets: a computer cuts lines at `MAX_LINE`
/// bytes, and each byte that isn't text becomes a three-byte mark.
pub const LINE_ROOM: usize = MAX_LINE * 3;

/// The longest message of a run: a line of characters JSON spells out
/// with six bytes each, and the little around it.
const FRAME_ROOM: u32 = (MAX_LINE * 6 + 1024) as u32;

/// The most characters kept of what a chain says it is at: a step's name
/// and the numbers around it.
const AT_ROOM: usize = 300;

/// Some text a command printed on another computer.
#[derive(Clone, Debug, PartialEq)]
pub struct Printed {
    pub stderr: bool,
    pub text: String,
    /// No line end followed the text: its line goes on in the next piece,
    /// or the output ended without one.
    pub open: bool,
}

/// What a run says of itself before it ends.
#[derive(Clone, Debug, PartialEq)]
pub enum RunEvent {
    /// The other computer was reached and has the request. The command
    /// may still wait there for an earlier run of it to end.
    Asked,
    /// The files that go with the run are on their way: `done` of `total`
    /// bytes sent. Said last with all of them sent.
    Sending {
        done: u64,
        total: u64,
    },
    /// The command started.
    Started,
    /// What a chain is at now: the step it runs, and which time that is.
    /// And how long the chain has run by then, unless that computer has a
    /// version that doesn't say, and whether that stands `still` for now.
    At {
        at: String,
        ran: Option<Duration>,
        still: bool,
    },
    Printed(Printed),
    /// How a step of a chain went, after the line that says so.
    Step(StepRun),
}

/// How a run on another computer ended. As it stands by default, this one
/// stopped it and heard no more.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RunEnd {
    /// None when something stopped the command.
    pub code: Option<i32>,
    /// How long it ran, by that computer's clock. None from a version that
    /// doesn't say.
    pub took: Option<Duration>,
}

impl Connection {
    /// Has the other computer do `run` with copies of `files`, and tells
    /// `tell` how the run goes, each piece of what it prints included.
    /// Dropping this hangs up, which stops the command there.
    pub async fn follow_run(
        &mut self,
        run: &RunOf,
        files: &[Local],
        mut tell: impl FnMut(RunEvent),
    ) -> anyhow::Result<RunEnd> {
        let announced = files.iter().map(|f| SentFile {
            var: f.var.clone(),
            name: f.name.clone(),
            size: f.size,
        });
        let ask = Request::RunRemote {
            run: run.clone(),
            files: announced.collect(),
        };
        self.send(&ask).await?;
        tell(RunEvent::Asked);
        let name = self.peer_name.clone();
        if !files.is_empty() {
            match self.run_answer().await? {
                Response::TakeFiles => self.send_files(files, &mut tell).await?,
                Response::Refused { reason } => return Err(refused(reason)),
                _ => bail!(
                    "{name} answered the files for the run with something else. Update \
                     Project Transfer on both computers."
                ),
            }
        }
        loop {
            match self.run_answer().await? {
                Response::RemoteStarted => tell(RunEvent::Started),
                Response::RemoteLine {
                    stderr,
                    mut text,
                    open,
                    step,
                } => {
                    cut(&mut text, LINE_ROOM);
                    tell(RunEvent::Printed(Printed { stderr, text, open }));
                    if let Some(step) = step {
                        tell(RunEvent::Step(StepRun {
                            step: tidy(&step.step, AT_ROOM),
                            run: tidy(&step.run, AT_ROOM),
                            project: step.project.map(|p| tidy(&p, AT_ROOM)),
                            ..step
                        }));
                    }
                }
                Response::RemoteAt { at, ran_ms, still } => tell(RunEvent::At {
                    // It stands beside this computer's own words.
                    at: tidy(&at, AT_ROOM),
                    ran: ran_ms.map(Duration::from_millis),
                    still,
                }),
                Response::RemoteExit { code, duration_ms } => {
                    self.close().await;
                    let took = duration_ms.map(Duration::from_millis);
                    return Ok(RunEnd { code, took });
                }
                Response::Refused { reason } => return Err(refused(reason)),
                _ => bail!(
                    "{name} answered the run with something else. Update Project Transfer \
                     on both computers."
                ),
            }
        }
    }
}

impl Connection {
    /// The next message of a run, which is never longer than a line of
    /// what the command prints.
    async fn run_answer(&mut self) -> anyhow::Result<Response> {
        match read_msg_limited(&mut self.stream, FRAME_ROOM).await {
            Ok(answer) => Ok(answer),
            Err(e) if e.is::<TooLong>() => Err(on_peer(format!(
                "{} sent more at once than a line of output can be, so the run was given \
                 up. Update Project Transfer on both computers, then try again.",
                self.peer_name
            ))),
            Err(e) if hung_up(&e) => {
                let name = &self.peer_name;
                info!("{name} closed the connection during a run: {e:#}");
                Err(lost(anyhow!(
                    "{name} closed the connection, as it does when Project Transfer quits or \
                     updates there. Run it again once {name} is online."
                )))
            }
            Err(e) => Err(lost(e)),
        }
    }

    async fn send_files(
        &mut self,
        files: &[Local],
        tell: &mut impl FnMut(RunEvent),
    ) -> anyhow::Result<()> {
        let all: Vec<_> = files.iter().map(|f| (f.path.as_path(), f.size)).collect();
        let fate = "The command didn't run.";
        let told = |done, total| tell(RunEvent::Sending { done, total });
        self.send_bytes(&all, fate, told).await
    }

    /// The bytes of each file, in the order they were announced, and just
    /// as many as were announced: a file that changed since is not sent in
    /// full, and all of it is given up, which `fate` says.
    pub(super) async fn send_bytes(
        &mut self,
        files: &[(&std::path::Path, u64)],
        fate: &str,
        mut tell: impl FnMut(u64, u64),
    ) -> anyhow::Result<()> {
        let total = files.iter().map(|f| f.1).sum();
        let mut done = 0;
        tell(done, total);
        let mut told = Instant::now();
        let mut buf = vec![0u8; CHUNK];
        for (path, size) in files {
            let shown = path.display();
            let unread = |e| anyhow!("`{shown}` can't be read: {e}. {fate}");
            let mut file = tokio::fs::File::open(path).await.map_err(unread)?;
            let before = file.metadata().await.map_err(unread)?;
            let changed = || anyhow!("`{shown}` changed while it was sent. {fate} Try again.");
            let mut left = *size;
            while left > 0 {
                let n = left.min(CHUNK as u64) as usize;
                let got = file.read(&mut buf[..n]).await.map_err(unread)?;
                if got == 0 {
                    return Err(changed());
                }
                self.stream.write_all(&buf[..got]).await.map_err(lost)?;
                (left, done) = (left - got as u64, done + got as u64);
                if told.elapsed() >= TELL_EVERY {
                    tell(done, total);
                    told = Instant::now();
                }
            }
            if file.read(&mut buf[..1]).await.map_err(unread)? > 0 {
                return Err(changed());
            }
            let after = file.metadata().await.map_err(unread)?;
            if !run_files::unchanged(&before, &after) {
                return Err(changed());
            }
        }
        // Not sent for a file that changed: then the other computer, which
        // waits for it, hears only that this one hung up, and runs nothing.
        self.stream.write_all(&[FILES_END]).await.map_err(lost)?;
        self.stream.flush().await.map_err(lost)?;
        tell(done, total);
        Ok(())
    }
}

/// Shortens `text` to at most `max` bytes, between two characters.
fn cut(text: &mut String, max: usize) {
    if text.len() <= max {
        return;
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
}

#[cfg(test)]
#[path = "remote_call_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "remote_files_tests.rs"]
mod files_tests;
