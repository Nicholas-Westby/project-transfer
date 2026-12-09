//! The asking side of `RunRemote` on the wire: sends the request, then
//! reads what the command prints until it ends. The other computer is
//! paired, which doesn't make it trusted with this computer's memory, so
//! nothing it sends is kept beyond what a command's line can be.

use super::client::Connection;
use super::fault::{lost, on_peer};
use crate::commands::MAX_LINE;
use crate::model::{CommandId, ProjectId};
use crate::protocol::{Request, Response, TooLong, read_msg_limited};
use anyhow::bail;

/// The longest a line's text gets: a computer cuts lines at `MAX_LINE`
/// bytes, and each byte that isn't text becomes a three-byte mark.
pub const LINE_ROOM: usize = MAX_LINE * 3;

/// The longest message of a run: a line of characters JSON spells out
/// with six bytes each, and the little around it.
const FRAME_ROOM: u32 = (MAX_LINE * 6 + 1024) as u32;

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
    /// The command started.
    Started,
    Printed(Printed),
}

impl Connection {
    /// Has the other computer run `command` and tells `tell` how the run
    /// goes, each piece of what it prints included. The exit code at the
    /// end is None when something stopped the command. Dropping this hangs
    /// up, which stops the command there.
    pub async fn follow_run(
        &mut self,
        project: ProjectId,
        command: CommandId,
        inputs: &[(String, String)],
        mut tell: impl FnMut(RunEvent),
    ) -> anyhow::Result<Option<i32>> {
        let run = Request::RunRemote {
            project,
            command,
            inputs: inputs.to_vec(),
        };
        self.send(&run).await?;
        tell(RunEvent::Asked);
        let name = self.peer_name.clone();
        loop {
            let answer = match read_msg_limited(&mut self.stream, FRAME_ROOM).await {
                Ok(answer) => answer,
                Err(e) if e.is::<TooLong>() => {
                    return Err(on_peer(format!(
                        "{name} sent more at once than a line of output can be, so the run \
                         was given up. Update Project Transfer on both computers, then try \
                         again."
                    )));
                }
                Err(e) => return Err(lost(e)),
            };
            match answer {
                Response::RemoteStarted => tell(RunEvent::Started),
                Response::RemoteLine {
                    stderr,
                    mut text,
                    open,
                } => {
                    cut(&mut text, LINE_ROOM);
                    tell(RunEvent::Printed(Printed { stderr, text, open }));
                }
                Response::RemoteExit { code } => {
                    self.close().await;
                    return Ok(code);
                }
                Response::Refused { reason } => bail!("{reason}"),
                _ => bail!(
                    "{name} answered the run with something else. Update Project Transfer \
                     on both computers."
                ),
            }
        }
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
