//! Streaming file content in 256 KiB chunks, either direction.

use super::window::{Awaiting, Counts, unless};
use super::{Run, Side};
use crate::manifest::{Entry, Kind, is_exec, mtime_ms};
use crate::model::{FolderId, Os, ProjectId};
use crate::net::{Place, lost};
use crate::protocol::{Request, Response};
use crate::transfer::baseline::fingerprint;
use crate::transfer::part_gone::part_gone;
use crate::transfer::prepare::unexpected;
use crate::transfer::{Applier, Progress, safe_join};
use anyhow::anyhow;
use std::io::Read;
use std::path::Path;
use std::time::{Duration, Instant};

const CHUNK: usize = 256 * 1024;
const PROGRESS_EVERY: Duration = Duration::from_millis(100);

impl Run<'_> {
    pub(super) fn tick(&mut self, rel: &str, force: bool) {
        if force || self.last_progress.elapsed() >= PROGRESS_EVERY {
            self.last_progress = Instant::now();
            let _ = self.progress.send(Progress::File {
                rel: rel.to_string(),
                bytes_done: self.bytes_done,
            });
        }
    }

    /// Notes how a file is as it goes, which can be otherwise than the
    /// preview had it: its user or a program goes on writing to it.
    fn going_as(&mut self, rel: &str, size: u64, mtime_ms: i64) {
        let print = fingerprint(rel, size, mtime_ms);
        self.sent.insert(rel.to_owned(), print);
    }

    pub(super) async fn file(&mut self, side: &Side, e: &Entry) -> anyhow::Result<()> {
        match side {
            Side::Push(root) => self.send_file(side, root, e).await,
            Side::Pull(_, project, folder) => {
                self.ask_for_file(side, *project, *folder, &e.rel).await
            }
        }
    }

    /// Stopping mid-file closes the connection, as the peer waits for the
    /// rest: it then discards what it has.
    async fn abort(&mut self, e: anyhow::Error) -> anyhow::Error {
        self.conn.close().await;
        e
    }

    async fn send_file(&mut self, side: &Side, root: &Path, e: &Entry) -> anyhow::Result<()> {
        let rel = &*e.rel;
        self.tick(rel, true);
        let opened = safe_join(root, rel).and_then(|p| {
            // Looked at before it is opened: whoever opens a pipe waits
            // until someone writes to it, and all of this with them.
            if !std::fs::symlink_metadata(&p)?.is_file() {
                return Ok(None);
            }
            let f = std::fs::File::open(&p)?;
            let meta = f.metadata()?;
            Ok(Some((f, meta)))
        });
        let (mut f, meta) = match opened {
            Ok(Some(x)) if x.1.is_file() => x,
            Ok(_) => {
                self.fail(rel, "It is no longer a file here.".into(), Place::Here);
                return Ok(());
            }
            Err(e) => {
                self.fail(rel, format!("Could not read it: {e}"), Place::Here);
                return Ok(());
            }
        };
        let size = meta.len();
        let exec = match e.kind {
            // The one that the copy there has.
            Kind::File { exec, .. } if self.no_exec => exec,
            Kind::File { exec, .. } if self.own_bit.contains(rel) => !exec,
            _ => is_exec(&meta),
        };
        let at = mtime_ms(&meta);
        let put = Request::PutFile {
            rel: rel.into(),
            size,
            mtime_ms: at,
            exec,
        };
        self.room(side).await?;
        self.going_as(rel, size, at);
        unless(self.cancel, self.conn.send(&put)).await?;
        let mut buf = vec![0u8; CHUNK];
        let mut left = size;
        while left > 0 {
            self.check_cancel()?;
            let want = left.min(CHUNK as u64) as usize;
            let n = match f.read(&mut buf[..want]) {
                Ok(0) | Err(_) => {
                    let why = format!("\"{rel}\" changed while it was being sent. Try again.");
                    return Err(self.abort(anyhow!(why)).await);
                }
                Ok(n) => n,
            };
            unless(self.cancel, self.conn.send_raw(&buf[..n])).await?;
            left -= n as u64;
            self.bytes_done += n as u64;
            self.tick(rel, false);
        }
        self.in_flight.push_back(Awaiting::Answer {
            rel: rel.into(),
            counts: Counts::File(size),
            what: "a file",
            part_gone: self.going.contains(rel),
        });
        Ok(())
    }

    /// Asks for a file without waiting for it; it is written when its turn
    /// in the answers comes.
    async fn ask_for_file(
        &mut self,
        side: &Side,
        project: ProjectId,
        folder: FolderId,
        rel: &str,
    ) -> anyhow::Result<()> {
        self.room(side).await?;
        let get = Request::GetFile {
            project,
            folder,
            rel: rel.into(),
        };
        unless(self.cancel, self.conn.send(&get)).await?;
        self.in_flight.push_back(Awaiting::File { rel: rel.into() });
        Ok(())
    }

    /// Writes the next file the peer sends: the oldest one asked for.
    pub(super) async fn receive_file(&mut self, a: &Applier, rel: &str) -> anyhow::Result<()> {
        self.tick(rel, true);
        let (size, mtime_ms, exec) = match self.answer().await? {
            Response::FileHeader {
                size,
                mtime_ms,
                exec,
            } => (size, mtime_ms, exec),
            Response::Refused { reason } => {
                self.fail(rel, reason, Place::Peer);
                return Ok(());
            }
            other => return Err(unexpected(self.conn, "a file request", other)),
        };
        let mut pending = match a.begin_file(rel) {
            Ok(p) => Some(p),
            Err(e) => {
                self.fail(rel, format!("Could not write it: {e}"), Place::Here);
                None
            }
        };
        let mut buf = vec![0u8; CHUNK];
        let mut left = size;
        while left > 0 {
            self.check_cancel()?;
            let want = left.min(CHUNK as u64) as usize;
            let n = unless(self.cancel, self.conn.read_raw(&mut buf[..want])).await?;
            if n == 0 {
                return Err(lost(anyhow!(
                    "{} closed the connection in the middle of \"{rel}\".",
                    self.conn.peer_name()
                )));
            }
            if let Some(p) = &mut pending
                && let Err(e) = p.write(&buf[..n])
            {
                self.fail(rel, format!("Could not write it: {e}"), Place::Here);
                pending = None;
            }
            left -= n as u64;
            self.bytes_done += n as u64;
            self.tick(rel, false);
        }
        if let Some(p) = pending {
            // Windows keeps no executable bit, so a file from it keeps the
            // one the copy here has.
            let none = self.no_exec || self.conn.peer_os() == Some(Os::Windows);
            let own = none || self.own_bit.contains(rel);
            let exec = (!own).then_some(exec);
            match self.finish_here(p, mtime_ms, exec).await {
                Ok(own) => {
                    self.going_as(rel, size, mtime_ms);
                    self.count(rel, Counts::File(size), own);
                }
                Err(e) => self.fail_here(rel, format!("Could not write it: {e}"), part_gone(&e)),
            }
        }
        Ok(())
    }
}
