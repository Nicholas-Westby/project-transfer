//! What a pass of a continuous push or pull does otherwise than a transfer
//! that its user looked over (`transfer::continuous`): it keeps what it did,
//! and takes nothing here that its own scan didn't find.

use super::{Run, run};
use crate::manifest::Change;
use crate::net::{Connection, Shared};
use crate::recovery::Stamp;
use crate::transfer::continuous::Pass;
use crate::transfer::op::{NotMade, Op};
use crate::transfer::preview::{FolderPreview, Preview};
use crate::transfer::recorded::Held;
use crate::transfer::{Applier, Bound, ByPass, PendingFile, Progress, Summary};
use anyhow::Context;
use std::io;
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

/// `execute` for a pass, which keeps in `pass` what it did.
pub(in crate::transfer) async fn execute_pass(
    conn: &mut Connection,
    shared: &Shared,
    preview: Preview,
    progress: UnboundedSender<Progress>,
    cancel: CancellationToken,
    pass: &mut Pass,
) -> anyhow::Result<Summary> {
    run(conn, shared, preview, progress, cancel, Some(pass)).await
}

impl Run<'_> {
    /// By which the other computer knows what this is a pass of.
    pub(super) fn pass_id(&self) -> Option<Uuid> {
        self.pass.as_ref().and_then(|p| p.id)
    }

    /// Puts in `held` what a pass knows of the folders it leaves out.
    pub(super) fn with_left_out(&self, mut held: Held) -> Held {
        if let Some(p) = &self.pass {
            held.fill(p.held.clone());
        }
        held
    }

    /// `applier`, which writes into the folder of `fp` here, as a pass has
    /// it, or a pull that is bound to its scan.
    pub(super) fn for_pass(&self, applier: Applier, fp: &FolderPreview) -> anyhow::Result<Applier> {
        let by = match (&self.pass, &fp.bound) {
            (Some(p), _) => {
                let found = p.scanned.get(&fp.folder);
                ByPass {
                    found: found.context("The folder here wasn't looked at.")?.clone(),
                    spare: p.spare.clone(),
                    taken: p.taken.clone(),
                }
            }
            (None, Bound::Here(found)) => ByPass::of_one(found.clone()),
            (None, Bound::No | Bound::There) => return Ok(applier),
        };
        Ok(applier.for_pass(by).until(self.cancel.clone()))
    }

    /// How many files the other computer is told of: with those that arrived
    /// by a pass before it, whose end it never heard of.
    pub(super) fn all_files(&self) -> u64 {
        self.summary.files + self.pass.as_ref().map_or(0, |p| p.late)
    }

    /// Keeps for a pass that breaks off how far it came.
    pub(super) fn note_part(&mut self) {
        self.note_sent();
        if let Some(p) = &mut self.pass {
            p.files = self.summary.files;
        }
    }

    /// Makes a small change here. A pass takes a folder away file by file,
    /// beside which its session goes on listening: Stop ends it between two
    /// of them.
    pub(super) async fn apply_here(
        &self,
        a: &Applier,
        rel: &str,
        op: Op<'_>,
    ) -> Result<Option<Stamp>, NotMade> {
        if self.pass.is_none() || !matches!(op, Op::Remove(true)) {
            return op.apply(a, rel);
        }
        let (a, rel) = (a.clone(), rel.to_owned());
        let gone = tokio::task::spawn_blocking(move || Op::Remove(true).apply(&a, &rel));
        gone.await.unwrap_or_else(|e| {
            Err(NotMade {
                why: format!("Could not remove it: {e}"),
                part_gone: true,
            })
        })
    }

    /// Gives a file that is all here its name, in a pass beside its session
    /// too: a version of the one it replaces is kept first, which takes a
    /// while where that is large.
    pub(super) async fn finish_here(
        &self,
        file: PendingFile,
        mtime_ms: i64,
        exec: Option<bool>,
    ) -> io::Result<Option<Stamp>> {
        if self.pass.is_none() {
            return file.finish(mtime_ms, exec);
        }
        let done = tokio::task::spawn_blocking(move || file.finish(mtime_ms, exec));
        done.await.unwrap_or_else(|e| Err(io::Error::other(e)))
    }

    /// Keeps for the pass which of the current folder's files were sent.
    pub(super) fn note_sent(&mut self) {
        let sent = std::mem::take(&mut self.sent);
        if let (Some(p), Some(at)) = (&mut self.pass, self.at) {
            p.asked.entry(at).or_default().files.extend(sent);
        }
    }

    /// The same for what is to go by `c`.
    pub(super) fn note_gone(&mut self, c: &Change) {
        let (rel, files) = match c {
            Change::RemoveFile(rel) => (rel.clone(), 1),
            Change::RemoveDir { rel, files, .. } => (format!("{rel}/"), (*files).max(1)),
            _ => return,
        };
        if let (Some(p), Some(at)) = (&mut self.pass, self.at) {
            p.asked.entry(at).or_default().gone.insert(rel, files);
        }
    }
}
