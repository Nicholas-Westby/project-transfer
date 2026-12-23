//! The answering side of `RunRemote`: asks the app core to run the command,
//! which decides whether the asker may, and passes on what it prints. The
//! core owns the run, so it shows on this computer like any other and its
//! user can stop it. Files the asker sends with the run come first: the
//! core says whether they may, and where they go.

use super::{Ctx, refused};
use crate::commands::CommandOutput;
use crate::model::InstanceId;
use crate::net::NetEvent;
use crate::protocol::{Response, RunOf, SentFile, write_msg};
use crate::run_files::{RunFolder, Unkept};
use crate::units::millis;
use anyhow::bail;
use std::pin::Pin;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite};
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;
use tokio_util::sync::{CancellationToken, DropGuard};

/// How long the asker gets to take what the command printed, and to send
/// the next piece of its files. Runs of one command take turns, so one
/// that does neither and never hangs up would keep everyone else from
/// theirs.
const TAKE_WAIT: Duration = Duration::from_secs(60);

/// How long it gets, for all that is left, once this computer stopped the
/// command. The run shows as running here until its output is handed on,
/// and whoever stopped it is watching.
const LAST_WORDS: Duration = Duration::from_secs(2);

const UNANSWERED: &str = "That computer can't run commands right now. Restart Project Transfer \
                          on it, then try again.";

/// A paired computer asks this one to run a command it keeps.
#[derive(Debug)]
pub struct RemoteRunRequest {
    pub peer: InstanceId,
    pub peer_name: String,
    pub run: RunOf,
    /// The files that came with the run, in their folder, which goes when
    /// this does unless the run takes it. None when none came.
    pub files: Option<RunFolder>,
    /// The run, or why there is none, in words for the asker. Closed when
    /// the asker hangs up before the command starts.
    pub reply: oneshot::Sender<Result<RemoteRun, String>>,
}

/// A paired computer has files to send with a run, which come only once
/// the core has said they may, and made room for them.
#[derive(Debug)]
pub struct RunFilesRequest {
    pub peer: InstanceId,
    pub peer_name: String,
    pub run: RunOf,
    pub files: Vec<SentFile>,
    /// Where they go, or why they may not come, in words for the asker.
    pub reply: oneshot::Sender<Result<RunFolder, String>>,
}

/// A command running for another computer.
#[derive(Debug)]
pub struct RemoteRun {
    /// What it prints, no faster than it is read, then how it ended.
    pub output: mpsc::Receiver<CommandOutput>,
    /// Dropped with the run, which stops the command: nobody is left to
    /// read what it prints.
    pub stop: DropGuard,
    /// Cancelled when this computer stops the command, whoever reads it.
    pub stopped_here: CancellationToken,
}

pub async fn run<S: AsyncRead + AsyncWrite + Unpin + Send>(
    ctx: &Ctx<'_>,
    stream: &mut S,
    run: RunOf,
    files: Vec<SentFile>,
) -> anyhow::Result<()> {
    let who = &ctx.peer.name;
    // The asker sends nothing more until it is told to send its files or
    // the run is over, so anything read meanwhile, the end of the
    // connection above all, means it gave up.
    let mut gone = [0u8; 1];
    let files = match files.is_empty() {
        true => None,
        false => {
            let (reply, room) = oneshot::channel();
            let ask = RunFilesRequest {
                peer: ctx.peer.id,
                peer_name: who.clone(),
                run: run.clone(),
                files,
                reply,
            };
            if ctx.shared.events.send(NetEvent::RunFiles(ask)).is_err() {
                return write_msg(stream, &refused(UNANSWERED)).await;
            }
            let room = tokio::select! {
                r = room => r,
                _ = stream.read(&mut gone) => bail!("{who} hung up before it sent its files"),
            };
            let folder = match room {
                Ok(Ok(folder)) => folder,
                Ok(Err(reason)) => return write_msg(stream, &refused(reason)).await,
                Err(_) => return write_msg(stream, &refused(UNANSWERED)).await,
            };
            write_msg(stream, &Response::TakeFiles).await?;
            // This computer's user was told the files are coming, so is told
            // when they don't all come too.
            let turned_away = |reason: String| {
                let peer_name = who.clone();
                let _ = ctx
                    .shared
                    .events
                    .send(NetEvent::Refused { peer_name, reason });
            };
            match folder.receive(stream, TAKE_WAIT).await {
                Ok(()) => Some(folder),
                Err(Unkept::Lost(why)) => {
                    turned_away(format!(
                        "its files for a run didn't all arrive ({why}), so the command didn't run."
                    ));
                    bail!("{who} didn't send all the files: {why}")
                }
                Err(Unkept::Refused(why)) => {
                    turned_away(format!("{why} The command didn't run."));
                    return write_msg(stream, &refused(why)).await;
                }
            }
        }
    };
    let (reply, started) = oneshot::channel();
    let ask = RemoteRunRequest {
        peer: ctx.peer.id,
        peer_name: who.clone(),
        run,
        files,
        reply,
    };
    if ctx.shared.events.send(NetEvent::RunRemote(ask)).is_err() {
        return write_msg(stream, &refused(UNANSWERED)).await;
    }
    let started = tokio::select! {
        s = started => s,
        _ = stream.read(&mut gone) => bail!("{who} hung up before its command started"),
    };
    let mut run = match started {
        Ok(Ok(run)) => run,
        Ok(Err(reason)) => return write_msg(stream, &refused(reason)).await,
        Err(_) => return write_msg(stream, &refused(UNANSWERED)).await,
    };
    // One time for the run, not one for each piece: an asker that takes
    // them slowly would have it again and again.
    let stopped_here = run.stopped_here.clone();
    let late = async move {
        stopped_here.cancelled().await;
        tokio::time::sleep(LAST_WORDS).await;
    };
    tokio::pin!(late);
    // Said apart from its output: a command may print nothing for long,
    // and the asker's time runs while the command waits its turn.
    hand_on(stream, &Response::RemoteStarted, late.as_mut(), who).await?;
    loop {
        let out = tokio::select! {
            out = run.output.recv() => out,
            // Leaving drops the run, which stops the command.
            _ = stream.read(&mut gone) => bail!("{who} hung up, which stopped its command"),
        };
        let (reply, last) = match out {
            Some(CommandOutput::Line { stderr, text, open }) => {
                let step = None;
                (
                    Response::RemoteLine {
                        stderr,
                        text,
                        open,
                        step,
                    },
                    false,
                )
            }
            Some(CommandOutput::Step { stderr, text, run }) => {
                let (open, step) = (false, Some(run));
                (
                    Response::RemoteLine {
                        stderr,
                        text,
                        open,
                        step,
                    },
                    false,
                )
            }
            Some(CommandOutput::At { at, ran, still }) => {
                let ran_ms = ran.map(millis);
                (Response::RemoteAt { at, ran_ms, still }, false)
            }
            Some(CommandOutput::Exited { code, took }) => {
                let duration_ms = Some(millis(took));
                (Response::RemoteExit { code, duration_ms }, true)
            }
            Some(CommandOutput::Failed(e)) => (refused(format!("The command failed: {e}")), true),
            None => (
                refused("What the command printed stopped coming. Run it again."),
                true,
            ),
        };
        hand_on(stream, &reply, late.as_mut(), who).await?;
        if last {
            return Ok(());
        }
    }
}

/// Sends `reply` to the asker `who`, as long as it takes what it is sent
/// and until it is `late`. Leaving with an error drops the run, which
/// stops the command.
async fn hand_on<S: AsyncWrite + Unpin>(
    stream: &mut S,
    reply: &Response,
    late: Pin<&mut impl Future<Output = ()>>,
    who: &str,
) -> anyhow::Result<()> {
    tokio::select! {
        sent = timeout(TAKE_WAIT, write_msg(stream, reply)) => match sent {
            Ok(sent) => sent,
            Err(_) => bail!(
                "{who} stopped reading what its command printed, which stopped the command"
            ),
        },
        _ = late => bail!(
            "{who} did not take the last of what its command printed after the command \
             was stopped here"
        ),
    }
}

#[cfg(test)]
#[path = "remote_run_tests.rs"]
mod tests;
