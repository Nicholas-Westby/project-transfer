//! Requests sent before the answers to earlier ones arrive, so a transfer
//! never sits idle for a round trip per file or folder. The other computer
//! answers in the order it was asked, so answers match the queue's order.

use super::{Run, Side};
use crate::protocol::Response;
use crate::recovery::Stamp;
use crate::transfer::Cancelled;
use crate::transfer::baseline::fingerprint;
use crate::transfer::prepare::unexpected;
use std::time::Duration;
use tokio::time::{Instant, timeout_at};
use tokio_util::sync::CancellationToken;

/// How many requests may wait for their answers. The computer that is not
/// reading has at most this many small messages waiting for it (answers in a
/// push, file requests in a pull), which fit in any socket buffer, so neither
/// computer blocks on a write the other is not reading.
pub(super) const WINDOW: usize = 32;
/// How long a push that broke off waits for answers that are on their way.
const HEARS: Duration = Duration::from_millis(300);

/// What a request still waiting for its answer was for.
pub(super) enum Awaiting {
    /// A pushed file or change, answered with Ok or Refused.
    Answer {
        rel: String,
        counts: Counts,
        /// Names the request when the answer is not one of those.
        what: &'static str,
        /// Whether a refusal may leave part of a folder on the other
        /// computer gone: the line removes one, or puts a file or link in
        /// its place. That computer removes a folder file by file, and its
        /// refusal doesn't say how far it got.
        part_gone: bool,
    },
    /// A file asked for in a pull, answered with its header and bytes.
    File { rel: String },
}

/// What an applied change adds to the summary.
#[derive(Clone, Copy)]
pub(super) enum Counts {
    /// A file with this many content bytes, or a link or a time (0 bytes).
    File(u64),
    Folder,
    Removal,
    /// What only sees to a name.
    Nothing,
}

/// Whether `answer` says that a change was made, and how the disk there has
/// the file where not as it was sent.
fn made(answer: &Response) -> Option<Option<Stamp>> {
    match *answer {
        Response::Ok => Some(None),
        Response::OwnTime { size, mtime_ms } => Some(Some((size, mtime_ms))),
        _ => None,
    }
}

/// `work` on the connection, given up once the transfer is cancelled: a
/// computer that hangs would keep it waiting for as long as it does. The
/// connection is out of step then and has to be closed. Cancel comes first
/// also where the answer is in already, or one that was cut off could still
/// pass for one that came to its end.
pub(super) async fn unless<T>(
    cancel: &CancellationToken,
    work: impl Future<Output = anyhow::Result<T>>,
) -> anyhow::Result<T> {
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(Cancelled.into()),
        done = work => done,
    }
}

impl Run<'_> {
    /// Makes room for one more request, waiting for the oldest answer while
    /// the window is full.
    pub(super) async fn room(&mut self, side: &Side) -> anyhow::Result<()> {
        while self.in_flight.len() >= WINDOW {
            self.settle_one(side).await?;
        }
        Ok(())
    }

    /// Waits for every answer still to come.
    pub(super) async fn settle_all(&mut self, side: &Side) -> anyhow::Result<()> {
        while !self.in_flight.is_empty() {
            self.settle_one(side).await?;
        }
        Ok(())
    }

    async fn settle_one(&mut self, side: &Side) -> anyhow::Result<()> {
        // It stays in the queue for as long as its answer isn't in.
        let answer = match self.in_flight.front() {
            Some(Awaiting::Answer { .. }) => Some(self.answer().await?),
            _ => None,
        };
        match (self.in_flight.pop_front(), answer) {
            (Some(asked @ Awaiting::Answer { .. }), Some(answer)) => {
                if let Some((what, other)) = self.answered(asked, answer) {
                    return Err(unexpected(self.conn, what, other));
                }
            }
            (Some(Awaiting::File { rel }), _) => match side {
                Side::Pull(a, ..) => self.receive_file(a, &rel).await?,
                Side::Push(_) => anyhow::bail!("a pulled file was awaited during a push"),
            },
            _ => {}
        }
        Ok(())
    }

    /// Notes what came of one request. Gives an answer to something else
    /// back, with what it should have been about.
    fn answered(&mut self, asked: Awaiting, answer: Response) -> Option<(&'static str, Response)> {
        let Awaiting::Answer {
            rel,
            counts,
            what,
            part_gone,
        } = asked
        else {
            return None;
        };
        match answer {
            Response::Refused { reason } => self.fail_there(&rel, reason, part_gone),
            answer => match made(&answer) {
                Some(own) => self.count(&rel, counts, own),
                None => return Some((what, answer)),
            },
        }
        None
    }

    /// Takes in the answers that are here already, once a push broke off:
    /// with a large file on its way none was read for a while, and what they
    /// are for did arrive, or a folder went in part. A stream that is out of
    /// step gives none.
    pub(super) async fn hear_out(&mut self) {
        let until = Instant::now() + HEARS;
        while let Some(Awaiting::Answer { .. }) = self.in_flight.front() {
            let Ok(Ok(answer)) = timeout_at(until, self.conn.recv()).await else {
                return;
            };
            let told = matches!(answer, Response::Refused { .. }) || made(&answer).is_some();
            if !told {
                return;
            }
            if let Some(asked) = self.in_flight.pop_front() {
                self.answered(asked, answer);
            }
        }
    }

    /// The next answer. A slow answer must not hold up cancelling.
    pub(super) async fn answer(&mut self) -> anyhow::Result<Response> {
        unless(self.cancel, self.conn.recv()).await
    }

    /// The line of `rel` went, and left the file there as `own` where not as
    /// it was sent.
    pub(super) fn count(&mut self, rel: &str, c: Counts, own: Option<Stamp>) {
        self.went.insert(rel.to_owned());
        if let Some((size, mtime_ms)) = own {
            let print = fingerprint(rel, size, mtime_ms);
            self.own_times.insert(rel.to_owned(), print);
        }
        match c {
            Counts::File(bytes) => {
                self.summary.files += 1;
                self.summary.bytes += bytes;
            }
            Counts::Folder => self.summary.folders += 1,
            Counts::Removal => self.summary.removed += 1,
            Counts::Nothing => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_answer_that_is_in_already_counts_for_nothing_once_it_is_cancelled() {
        let cancel = CancellationToken::new();
        assert!(unless(&cancel, async { Ok(7) }).await.is_ok_and(|n| n == 7));
        cancel.cancel();
        // By chance it could come out right once.
        for _ in 0..64 {
            let done = unless(&cancel, async { Ok(7) }).await;
            assert!(done.is_err_and(|e| e.is::<Cancelled>()));
        }
    }
}
