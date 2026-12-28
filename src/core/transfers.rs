//! Push and pull from the UI's side: preview, confirm, run, cancel.
//!
//! The connection that built the preview is kept for running it, so the
//! peer's per-connection scan state matches what the user confirmed. If it
//! drops while the preview is open, running fails and asks for a new preview.

use super::progress;
use super::state::TransferState;
pub(super) use super::transfer_slot::Slot;
use super::transfer_slot::{Asked, Choice, apply_all};
use super::transfer_words::{done_sentence, listed_sentence, verb};
use super::{BatchStep, Core, Stopped, lock};
use crate::model::{Direction, LastStarted, ProjectId, TransferKind};
use crate::net::lost;
use crate::transfer::link::Link;
use crate::transfer::listed::Listed;
use crate::transfer::seen::{DIFFERS, Seen};
use crate::transfer::{self, Preview, TransferRequest};
use anyhow::bail;
use std::time::Instant;
use tokio_util::sync::CancellationToken;
use tracing::warn;

pub(super) const BUSY: &str =
    "A transfer is already under way. Wait for it to finish or cancel it.";

impl Core {
    pub(super) fn busy(&self) -> bool {
        self.ui.lock().transfer.busy()
    }

    /// A sync looks at both sides first and previews whichever direction
    /// it picks; `req.direction` is then ignored. With what its user had in
    /// front of them, `seen`, it runs at once if it does just that.
    pub(super) fn prepare(
        &self,
        req: TransferRequest,
        sync: bool,
        seen: Option<Seen>,
    ) -> anyhow::Result<()> {
        if self.busy() {
            bail!(BUSY);
        }
        // The way the open sync preview went, so comparing it again can say
        // when it turns around.
        let shown = match &self.ui.lock().transfer {
            TransferState::Ready(p) if sync && p.sync.is_some() => Some(p.request.direction),
            _ => None,
        };
        let generation = {
            let mut slot = lock(&self.transfer);
            // Again, now that nothing else can take the place: a pull a
            // program asked for may have, since the look above.
            if self.busy() {
                bail!(BUSY);
            }
            let g = slot.reset();
            slot.ask(Asked::One(req.clone(), sync));
            if let Some(seen) = seen.as_ref().filter(|_| req.only_chosen) {
                let tick = |l: &Listed| Choice {
                    project: req.project,
                    folder: l.folder,
                    rel: l.rel.clone(),
                    ticked: true,
                };
                slot.choose(seen.files.iter().map(tick).collect());
            }
            self.stop_viewer();
            self.ui.update(|s| {
                s.transfer = TransferState::Preparing;
                // A file of the old preview may be gone from the new one.
                s.file_view = None;
            });
            // A transfer goes first: the check under way follows it. Once
            // it is under way, so a check can't start in between.
            self.stop_checks();
            g
        };
        let core = self.clone();
        tokio::spawn(async move {
            let result = async {
                let mut conn = core.connect(req.peer).await.map_err(lost)?;
                let preview = if sync {
                    let (mut p, choice) =
                        transfer::prepare_sync(&mut conn, &core.shared, req.clone()).await?;
                    // With nothing to do, neither way moves anything.
                    if shown.is_some_and(|d| d != choice.direction) && !p.is_empty() {
                        p.warnings.insert(0, choice.turned_around());
                    }
                    p.sync = Some(choice);
                    p
                } else {
                    transfer::prepare(&mut conn, &core.shared, req.clone()).await?
                };
                anyhow::Ok((conn, preview))
            }
            .await;
            // The UI changes under the slot lock (always slot, then UI), so
            // what it shows always matches what the slot holds.
            let mut slot = lock(&core.transfer);
            if slot.generation != generation {
                return;
            }
            match result {
                Ok((conn, mut preview)) => {
                    if let Some(seen) = seen.as_ref().filter(|_| req.only_chosen) {
                        let held = seen.held_back(&preview);
                        slot.unchoose(|c| {
                            held.iter().any(|(f, rel)| *f == c.folder && *rel == c.rel)
                        });
                    }
                    slot.apply_choices(&mut preview);
                    if seen.as_ref().is_some_and(|s| s.covers(&preview)) {
                        slot.offer(generation, conn, preview);
                        slot.listed = seen;
                        drop(slot);
                        if let Err(e) = core.execute() {
                            core.ui.error(format!("{e:#}"));
                        }
                        return;
                    }
                    if seen.is_some_and(|s| !s.review) && !preview.is_empty() {
                        preview.warnings.insert(0, DIFFERS.into());
                    }
                    let shown = preview.clone();
                    slot.offer(generation, conn, preview);
                    core.ui.update(|s| s.transfer = TransferState::Ready(shown));
                }
                Err(e) => {
                    core.list_unapproved(&req, &e);
                    let stopped = Stopped::of(&e, false);
                    let verb = if sync {
                        "sync"
                    } else {
                        verb(req.direction, false)
                    };
                    let said = stopped.said(&core.peer_name(req.peer));
                    let text = format!("Could not prepare the {verb}: {said}");
                    match stopped.unapproved {
                        Some(_) => core.ui.warn(text),
                        None => core.ui.error(text),
                    }
                    core.ui
                        .update(|s| s.transfer = TransferState::Failed(stopped));
                }
            }
        });
        Ok(())
    }

    /// Builds the open preview, of one project or a batch, again from the
    /// request behind it, so a changed ignore list shows at once.
    pub(super) fn compare_again(&self) -> anyhow::Result<()> {
        let open = match &self.ui.lock().transfer {
            TransferState::Ready(_) => true,
            TransferState::Batch(b) => b.step == BatchStep::Ready,
            _ => false,
        };
        if !open {
            return Ok(());
        }
        let asked = lock(&self.transfer).asked.clone();
        match asked {
            Some(Asked::One(req, sync)) => self.prepare(req, sync, None),
            Some(Asked::Batch(req)) => self.prepare_batch(req),
            None => Ok(()),
        }
    }

    pub(super) fn execute(&self) -> anyhow::Result<()> {
        if lock(&self.transfer).has_batch() {
            return self.execute_batch();
        }
        let started = Instant::now();
        let cancel = CancellationToken::new();
        let (mut conn, preview, generation) = {
            let mut slot = lock(&self.transfer);
            let Some((conn, preview)) = slot.take_ready() else {
                bail!("There is no preview to confirm. Prepare the transfer again.");
            };
            slot.cancel = Some(cancel.clone());
            let (files, total) = preview.totals();
            self.stop_viewer();
            self.ui.update(|s| {
                s.file_view = None;
                s.transfer = TransferState::Running {
                    done: 0,
                    total,
                    files,
                    current: String::new(),
                    started,
                    left: None,
                }
            });
            (conn, preview, slot.generation)
        };
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        progress::follow(self.ui.clone(), rx, started);
        let remembered = last_started(&preview);
        let core = self.clone();
        tokio::spawn(async move {
            // Confirming is what the Dock menu offers to repeat.
            if let Err(e) = core
                .update_settings(|s| s.last_started = Some(remembered))
                .await
            {
                warn!("could not remember this transfer for the Dock menu: {e:#}");
            }
            let req = preview.request.clone();
            let link = preview.link.clone();
            let peer = core.peer_name(req.peer);
            let record = core.track_files(&req);
            let result = transfer::execute(&mut conn, &core.shared, preview, tx, cancel).await;
            let outcome = (&result).into();
            let words = match lock(&core.transfer).listed {
                Some(_) => listed_sentence,
                None => done_sentence,
            };
            let (text, state) = match result {
                Ok(summary) => (
                    words(req.direction, &peer, &summary),
                    TransferState::Finished(summary),
                ),
                Err(e) => {
                    let stopped = Stopped::of(&e, true);
                    let (verb, said) = (verb(req.direction, false), stopped.said(&peer));
                    (
                        format!("The {verb} with {peer} stopped: {said}"),
                        TransferState::Failed(stopped),
                    )
                }
            };
            let whole = matches!(&state, TransferState::Finished(s) if s.failures.is_empty());
            if let Some(record) = record {
                record.said(outcome, text.as_str());
            }
            core.after_transfer(req.project, link.as_ref()).await;
            if let (Direction::Pull, TransferState::Finished(sum)) = (req.direction, &state) {
                core.arrived(
                    req.project,
                    req.peer,
                    [sum.files, 0, 0, sum.failures.len() as u64],
                    true,
                );
            }
            match &state {
                TransferState::Failed(_) => core.ui.error(text),
                // A warning stands out in the strip and in the log.
                _ if !whole => core.ui.warn(text),
                _ => core.ui.info(text),
            }
            let mut slot = lock(&core.transfer);
            slot.cancel = None;
            if slot.generation != generation {
                return;
            }
            match slot.listed.take().filter(|_| whole) {
                // All its user had in sight went: the strip says so, and
                // the list without it. A sheet would only want closing.
                Some(seen) => {
                    slot.close();
                    core.ui.update(|s| {
                        s.changes.went(req.project, &seen);
                        s.transfer = TransferState::Idle;
                    });
                }
                None => core.ui.update(|s| s.transfer = state),
            }
        });
        Ok(())
    }

    /// Shows what the transfer of `project` changed, files what the other
    /// computer has for it under the id it just took on, and checks it for
    /// changes again if it is starred.
    pub(super) async fn after_transfer(&self, project: ProjectId, link: Option<&Link>) {
        self.sync_projects().await;
        let Some(l) = link else {
            self.check_soon(project);
            return;
        };
        self.follow_link(l).await;
        // Under the id the star moved to.
        self.check_soon(l.to);
        // Until the next poll, which is asked for now.
        self.ui.update(|s| {
            if s.project(l.from).is_none()
                && s.project(l.to).is_some()
                && let Some(r) = s.remote_projects.remove(&l.from)
            {
                s.remote_projects.insert(l.to, r);
            }
        });
        self.poll_now.notify_one();
    }

    pub(super) fn cancel_transfer(&self) {
        if running(&self.ui.lock().transfer) {
            if let Some(c) = &lock(&self.transfer).cancel {
                c.cancel();
            }
            self.ui
                .info("Cancelling the transfer. Files already copied stay in place.");
        } else {
            self.dismiss_transfer();
        }
    }

    pub(super) fn dismiss_transfer(&self) {
        // Looked at with the place held, so a pull a program asked for
        // can't begin to write in between.
        let mut slot = lock(&self.transfer);
        if running(&self.ui.lock().transfer) {
            return;
        }
        // Only a pull a program asked for can be stopped while it still
        // compares: closing it here is what stops it.
        if let Some(stop) = slot.cancel.take() {
            stop.cancel();
        }
        slot.why = None;
        slot.close();
        self.stop_viewer();
        self.ui.update(|s| {
            s.transfer = TransferState::Idle;
            s.by_program = None;
            s.file_view = None;
        });
    }

    /// Unticks lines of the open preview, or ticks them again.
    pub(super) fn choose(&self, choices: Vec<Choice>) {
        let mut slot = lock(&self.transfer);
        slot.choose(choices.clone());
        self.ui.update(|s| match &mut s.transfer {
            TransferState::Ready(p) => apply_all(&choices, p),
            TransferState::Batch(b) if b.step == BatchStep::Ready => {
                for p in b.items.iter_mut().filter_map(|i| i.preview.as_mut()) {
                    apply_all(&choices, std::sync::Arc::make_mut(p));
                }
            }
            _ => {}
        });
    }
}

/// Copying files, which only cancelling stops.
fn running(t: &TransferState) -> bool {
    match t {
        TransferState::Running { .. } => true,
        TransferState::Batch(b) => matches!(b.step, BatchStep::Running(_)),
        _ => false,
    }
}

/// The transfer `p` runs, as the Dock menu repeats it.
fn last_started(p: &Preview) -> LastStarted {
    let kind = match (p.sync.is_some(), p.request.direction) {
        (true, _) => TransferKind::Sync,
        (false, Direction::Push) => TransferKind::Push,
        (false, Direction::Pull) => TransferKind::Pull,
    };
    LastStarted {
        kind,
        project: p.request.project,
        peer: p.request.peer,
    }
}

#[cfg(test)]
#[path = "transfers_tests.rs"]
mod tests;
