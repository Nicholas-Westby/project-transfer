//! Reading a file on a paired computer, to show it: the start of a text,
//! all of a picture, or a still that computer makes of what only it can
//! read.

use super::Connection;
use super::server::is_eof;
use crate::model::{FolderId, ProjectId};
use crate::protocol::{MAX_PART, Request, Response, read_msg_limited};
use anyhow::anyhow;
use std::time::Duration;
use tokio::time::timeout;

/// How long a part may take to arrive. It is at most 1 MiB, so this only
/// runs out when the other computer stopped answering.
const PART_WAIT: Duration = Duration::from_secs(30);
/// How long all of a picture may take, and how long a still, which the
/// other computer has to make first, perhaps after another one. It goes by
/// this too (`handlers::peek`).
const ALL_WAIT: Duration = Duration::from_secs(120);
pub(super) const STILL_WAIT: Duration = Duration::from_secs(45);
/// A part's header and a refusal are short; a longer answer is refused
/// before it is read.
const ANSWER_MAX: u32 = 64 * 1024;
/// More pixels to a side than any picture has. A side is only said.
const WIDEST: u32 = 1_000_000;

/// A file on the other computer, or as much of its start as was read.
#[derive(Clone, Debug, PartialEq)]
pub struct FilePart {
    /// The whole file's size.
    pub size: u64,
    pub mtime_ms: i64,
    pub bytes: Vec<u8>,
}

/// A picture that the other computer made of a file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StillPart {
    /// As wide and high as the file has it, as far as that computer says.
    pub sides: Option<[u32; 2]>,
    /// The file ends before the picture in it does, as that computer says.
    pub cut_short: bool,
    pub png: Vec<u8>,
}

/// Which file is read.
#[derive(Clone, Copy, Debug)]
pub struct At<'a> {
    pub project: ProjectId,
    pub folder: FolderId,
    pub rel: &'a str,
}

/// Why the other computer's copy could not be read.
#[derive(Debug)]
pub enum PartError {
    /// It turned the request down; the reason is worded for this computer.
    Refused(String),
    /// It closed the connection without answering, as a version that
    /// doesn't know the request does.
    Unanswered,
    /// The connection failed some other way.
    Failed(anyhow::Error),
    /// It stopped answering before the part arrived.
    TimedOut,
    /// The file isn't the one any more whose start was read.
    Changed,
}

impl PartError {
    /// What happened and what to do, for the viewer's pane.
    pub fn sentence(&self, peer: &str) -> String {
        match self {
            PartError::Refused(reason) => reason.clone(),
            PartError::Unanswered => format!(
                "{peer} closed the connection without sending its copy. It may run an older \
                 version of Project Transfer; update it there to see its copy here."
            ),
            PartError::TimedOut => format!(
                "{peer} stopped answering before its copy arrived. Close this and try again in \
                 a moment."
            ),
            PartError::Changed => format!(
                "The copy on {peer} changed while it was read. Close this and open it again."
            ),
            PartError::Failed(e) => format!(
                "Could not read the copy on {peer} ({e:#}). Close this and try again in a moment."
            ),
        }
    }
}

impl Connection {
    /// Reads up to `max` bytes from the start of the other computer's copy
    /// of a file, and the size of all of it.
    pub async fn read_part(&mut self, at: At<'_>, max: u64) -> Result<FilePart, PartError> {
        in_time(PART_WAIT, self.part(at, 0, max)).await
    }

    /// Reads what is left of a file whose start is `part`. Whoever calls
    /// this has made sure that it isn't too much, and that the other
    /// computer sends more than the start (`shows_pictures`).
    pub async fn read_rest(&mut self, at: At<'_>, part: &mut FilePart) -> Result<(), PartError> {
        let all = async {
            while (part.bytes.len() as u64) < part.size {
                let from = part.bytes.len() as u64;
                let left = part.size - from;
                let next = timeout(PART_WAIT, self.part(at, from, left)).await;
                let next = next.unwrap_or(Err(PartError::TimedOut))?;
                let same = (next.size, next.mtime_ms) == (part.size, part.mtime_ms);
                if !same || next.bytes.is_empty() {
                    return Err(PartError::Changed);
                }
                part.bytes.extend(next.bytes);
            }
            Ok(())
        };
        in_time(ALL_WAIT, all).await
    }

    /// The picture that the other computer makes of a file, if it can. It
    /// may be sent only to one that `shows_pictures`.
    pub async fn read_still(&mut self, at: At<'_>) -> Result<Option<StillPart>, PartError> {
        in_time(STILL_WAIT, self.still(at)).await
    }

    /// Whether the other computer's version sends all of a file, and a
    /// still of one.
    pub async fn shows_pictures(&mut self) -> Result<bool, PartError> {
        let status = async {
            match self.request(&Request::Status).await {
                Ok(Response::Status { pictures, .. }) => Ok(pictures),
                Ok(Response::Refused { reason }) => Err(PartError::Refused(reason)),
                Ok(other) => Err(self.odd("a question about itself", &other)),
                Err(e) => Err(PartError::Failed(e)),
            }
        };
        in_time(PART_WAIT, status).await
    }

    async fn part(&mut self, at: At<'_>, from: u64, max: u64) -> Result<FilePart, PartError> {
        let ask = Request::ReadFile {
            project: at.project,
            folder: at.folder,
            rel: at.rel.into(),
            max,
            from,
        };
        let (size, mtime_ms, len) = match self.answer(&ask).await? {
            Response::FilePart {
                size,
                mtime_ms,
                len,
            } => (size, mtime_ms, len),
            other => return Err(self.odd("the file request", &other)),
        };
        let bytes = self.raw(len, max).await?;
        Ok(FilePart {
            size,
            mtime_ms,
            bytes,
        })
    }

    async fn still(&mut self, at: At<'_>) -> Result<Option<StillPart>, PartError> {
        let ask = Request::ReadStill {
            project: at.project,
            folder: at.folder,
            rel: at.rel.into(),
        };
        let (sides, cut_short, len) = match self.answer(&ask).await? {
            Response::Still {
                sides,
                cut_short,
                len,
            } => (sides, cut_short, len),
            other => return Err(self.odd("the request for a still", &other)),
        };
        let png = self.raw(len, MAX_PART).await?;
        let sides = sides.filter(|s| s.iter().all(|side| (1..=WIDEST).contains(side)));
        Ok((!png.is_empty()).then_some(StillPart {
            sides,
            cut_short,
            png,
        }))
    }

    /// What the other computer answers `ask` with, unless it refuses.
    async fn answer(&mut self, ask: &Request) -> Result<Response, PartError> {
        let answer = async {
            self.send(ask).await?;
            read_msg_limited(&mut self.stream, ANSWER_MAX).await
        };
        match answer.await {
            Ok(Response::Refused { reason }) => Err(PartError::Refused(reason)),
            Ok(answer) => Ok(answer),
            Err(e) if is_eof(&e) => Err(PartError::Unanswered),
            Err(e) => Err(PartError::Failed(e)),
        }
    }

    /// The `len` bytes that follow an answer, of which `max` were asked for.
    async fn raw(&mut self, len: u64, max: u64) -> Result<Vec<u8>, PartError> {
        // Never trust a length enough to hold more than was asked for.
        if len > max.min(MAX_PART) {
            let why = format!(
                "{} sent more of the file than was asked for",
                self.peer_name
            );
            return Err(PartError::Failed(anyhow!(why)));
        }
        let mut bytes = Vec::with_capacity(len as usize);
        self.recv_raw(len, &mut bytes)
            .await
            .map_err(PartError::Failed)?;
        Ok(bytes)
    }

    fn odd(&self, what: &str, answer: &Response) -> PartError {
        let name = &self.peer_name;
        PartError::Failed(anyhow!("{name} answered {what} with {answer:?}"))
    }
}

async fn in_time<T>(
    wait: Duration,
    read: impl Future<Output = Result<T, PartError>>,
) -> Result<T, PartError> {
    let read = timeout(wait, read).await;
    read.unwrap_or(Err(PartError::TimedOut))
}

#[cfg(test)]
#[path = "peek_tests.rs"]
mod tests;
