//! A push that goes on over a connection, from its first folder on.

use super::GrantUse;
use super::push::Incoming;
use crate::model::{FolderId, ProjectId};
use crate::net::Writing;
use crate::net::continuous::{OfPass, Steps};
use crate::net::transfer_events::{Active, Counts};
use crate::protocol::Response;
use crate::recovery::Stamp;
use crate::transfer::{Applier, Op, PendingFile};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

pub(super) const NO_PUSH: &str = "No push is in progress on this connection. Start the push again.";
/// The computer that pushed began another push of the project, which took
/// this one's place; this one's connection outlived it a moment.
const TAKEN: &str = "A newer push of this project from the same computer took this one's place.";
/// Its user here stopped the continuous push, or nothing was heard of it.
pub(super) const OVER: &str = "The continuous push isn't on any more on the receiving computer.";

pub struct PushState {
    pub(super) event: Active,
    pub(super) project: ProjectId,
    pub(super) folder: FolderId,
    pub(super) applier: Applier,
    /// Holds the project from the push's first folder to its end, so that
    /// no pull here writes into it meanwhile.
    pub(super) writing: Writing,
    /// Files written in this push, across its folders.
    pub(super) files: u64,
    pub(super) removed: u64,
    /// Folders made in it.
    pub(super) folders: u64,
    /// Their content bytes, for the log.
    pub(super) bytes: u64,
    /// Entries refused in this push, across its folders.
    pub(super) failed: u64,
    /// Since the first folder of this push began.
    pub(super) started: Instant,
    /// None for a computer that may push whatever it likes, and for a pass.
    pub(super) used: Option<GrantUse>,
    /// Set for a pass of a continuous push that is on here.
    pub(super) pass: Option<OfPass>,
    pub(super) steps: Steps,
    /// See `Request::BeginPush`.
    pub(super) own_times: bool,
}

impl PushState {
    /// Makes one of its small changes here, and counts it. Returns what the
    /// other computer hears of it, and fails with a sentence for it.
    pub(super) fn apply(&mut self, rel: &str, op: Op<'_>) -> Result<Response, String> {
        let steps = self.steps.clone();
        let _step = steps.step();
        if let Some(why) = self.ended() {
            return Err(why.into());
        }
        // What this push already brought, by another name: a folder that is
        // spelled anew comes under both of its names, and once the old name of
        // something goes, nothing is removed.
        let again = self.applier.wrote(rel);
        let before = self.applier.taken();
        let done = op.apply(&self.applier, rel).map_err(|e| e.why);
        let took = self.applier.taken() > before;
        match op {
            // Of a folder that couldn't go some files can have gone.
            Op::Remove(_) if !again && (took || done.is_ok()) => self.went(rel, !took),
            _ if done.is_err() => {}
            Op::MakeDir => self.folders += u64::from(!again),
            Op::Symlink(_) => self.came(rel, 0),
            _ => {}
        }
        done.map(|own| self.made(own))
    }

    /// Gives a file that is all here its name, and counts it. As `apply`.
    pub(super) fn finish(
        &mut self,
        pending: PendingFile,
        file: &Incoming<'_>,
        exec: Option<bool>,
    ) -> Result<Response, String> {
        let steps = self.steps.clone();
        let _step = steps.step();
        if let Some(why) = self.ended() {
            return Err(why.into());
        }
        let done = pending.finish(file.mtime_ms, exec);
        let own = done.map_err(|e| format!("Could not write it: {e}"))?;
        self.came(file.rel, file.size);
        Ok(self.made(own))
    }

    /// What the other computer hears of a change that was made, which left
    /// the file on this disk as `own` where not as it was sent.
    fn made(&self, own: Option<Stamp>) -> Response {
        match own.filter(|_| self.own_times) {
            Some((size, mtime_ms)) => Response::OwnTime { size, mtime_ms },
            None => Response::Ok,
        }
    }

    /// A file or link arrived, a file with so many bytes.
    fn came(&mut self, rel: &str, bytes: u64) {
        self.files += 1;
        self.bytes += bytes;
        self.tell();
        if let Some(p) = &self.pass {
            p.came.came(self.folder, rel);
        }
    }

    /// A file, folder or link was removed, which took no file along if
    /// `empty`.
    fn went(&mut self, rel: &str, empty: bool) {
        self.removed += 1;
        self.tell();
        if let Some(p) = &self.pass {
            p.came.went(self.folder, rel, empty);
        }
    }

    /// Has its event say how far it came. A folder that went counts once in
    /// it, as on the computer that pushes.
    pub(super) fn tell(&mut self) {
        self.event.so_far(Counts {
            files: self.files,
            removed: Some(self.removed),
            failed: Some(self.failed),
        });
    }

    /// Why nothing more is written for it, once that is so.
    pub(super) fn ended(&self) -> Option<&'static str> {
        match self.steps.over.is_cancelled() {
            _ if !self.writing.held() => Some(TAKEN),
            false => None,
            true if self.pass.is_some() => Some(OVER),
            true => Some(TAKEN),
        }
    }
}

/// Comes once the pass `of` is over and its computer had a moment to hang
/// up, as it does when it hears of that. One that sleeps or lost its network
/// hears nothing, and its connection would hold the project here for minutes.
pub(in crate::net) async fn hangs(of: Option<CancellationToken>) {
    const MOMENT: Duration = Duration::from_secs(2);
    match of {
        Some(over) => over.cancelled().await,
        None => std::future::pending().await,
    }
    tokio::time::sleep(MOMENT).await;
}
