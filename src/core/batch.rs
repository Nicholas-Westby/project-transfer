//! Several projects with one computer: each compared as its own button
//! would, then all run, one after another, after one confirmation.
//!
//! One connection carries the whole batch, as one carries a single
//! transfer from its preview to its end: the other computer keeps what it
//! scanned with the connection, and a computer behind NAT is called back
//! once, not once per project. A project that fails part way can leave the
//! connection out of step, so the batch goes on only once the other
//! computer answers over it as expected (`answers`).

use super::batch_state::{Batch, BatchItem, BatchStep, ItemState};
use super::state::TransferState;
use super::transfer_slot::Asked;
use super::transfer_words::verb;
use super::transfers::BUSY;
use super::{Core, Stopped, lock};
use crate::model::{Direction, ProjectId, TransferKind};
use crate::net::{Connection, lost};
use crate::protocol::{Request, Response};
use crate::transfer::batch::clashes;
use crate::transfer::{self, BatchRequest, TransferRequest};
use anyhow::bail;
use std::collections::HashMap;
use std::sync::Arc;

impl Core {
    pub(super) fn prepare_batch(&self, req: BatchRequest) -> anyhow::Result<()> {
        if self.busy() {
            bail!(BUSY);
        }
        if req.projects.is_empty() {
            bail!("Tick the projects to transfer first.");
        }
        let items = {
            let s = self.ui.lock();
            let name = |id| {
                s.project(id)
                    .map(|p| p.name.clone())
                    .or_else(|| s.remote_projects.get(&id).map(|p| p.name.clone()))
            };
            req.projects
                .iter()
                .map(|&project| BatchItem {
                    project,
                    // Asked of the other computer once connected.
                    name: name(project).unwrap_or_default(),
                    preview: None,
                    state: ItemState::Waiting,
                })
                .collect()
        };
        let batch = Batch {
            peer: req.peer,
            kind: req.kind,
            items,
            step: BatchStep::Comparing,
        };
        let shown = ways(&self.ui.lock().transfer);
        let (generation, look) = {
            let mut slot = lock(&self.transfer);
            // See `prepare`.
            if self.busy() {
                bail!(BUSY);
            }
            let g = slot.reset();
            slot.ask(Asked::Batch(req.clone()));
            self.stop_viewer();
            self.ui.update(|s| {
                s.transfer = TransferState::Batch(batch);
                s.file_view = None;
            });
            self.stop_checks();
            self.give_way();
            (g, slot.look())
        };
        let compared = self.clone().compare_all(req, generation, shown);
        tokio::spawn(look.run_until_cancelled_owned(compared));
        Ok(())
    }

    /// Compares each project in turn over one connection, then hands the
    /// previews to the slot for `execute_batch`. `shown` is the way each
    /// project of the sync preview this one replaces went.
    async fn compare_all(
        self,
        req: BatchRequest,
        generation: u64,
        shown: HashMap<ProjectId, Direction>,
    ) {
        let peer = self.peer_name(req.peer);
        self.aside_gone().await;
        let mut conn = match self.connect(req.peer).await {
            Ok(conn) => conn,
            Err(e) => return self.fail_batch(generation, &peer, Stopped::of(&lost(e), false)),
        };
        self.name_the_rest(&mut conn, generation).await;
        let mut previews = Vec::with_capacity(req.projects.len());
        for (i, &project) in req.projects.iter().enumerate() {
            if !self.change_batch(generation, |b| b.items[i].state = ItemState::Comparing) {
                return;
            }
            let one = TransferRequest {
                peer: req.peer,
                project,
                direction: way(req.kind),
                send_everything: req.send_everything,
                only_chosen: false,
            };
            let result = match req.kind {
                TransferKind::Sync => transfer::prepare_sync(&mut conn, &self.shared, one.clone())
                    .await
                    .map(|(mut p, choice)| {
                        // With nothing to do, neither way moves anything.
                        let was = shown.get(&project);
                        if was.is_some_and(|d| *d != choice.direction) && !p.is_empty() {
                            p.warnings.insert(0, choice.turned_around());
                        }
                        p.sync = Some(choice);
                        p
                    }),
                TransferKind::Push | TransferKind::Pull => {
                    transfer::prepare(&mut conn, &self.shared, one.clone()).await
                }
            };
            // A project's own problem leaves the connection as it was; a
            // lost one leaves nothing to compare the rest over, or to run
            // those already compared.
            if let Err(e) = &result
                && !answers(&mut conn).await
            {
                self.fail_batch(generation, &peer, Stopped::of(e, false));
                return;
            }
            let result = result.map(|mut p| {
                lock(&self.transfer).apply_choices(&mut p);
                p
            });
            let (shown, state) = match &result {
                Ok(p) => (Some(Arc::new(p.clone())), ItemState::Ready),
                Err(e) => (None, ItemState::LeftOut(Stopped::of(e, false).said(&peer))),
            };
            let changed = self.change_batch(generation, |b| {
                b.items[i].preview = shown;
                b.items[i].state = state;
            });
            if !changed {
                return;
            }
            if let Err(e) = &result {
                self.list_unapproved(&one, e);
            }
            previews.push(result.ok());
        }
        let names = self.item_names();
        let found = {
            let named: Vec<_> = names
                .iter()
                .map(String::as_str)
                .zip(previews.iter().map(Option::as_ref))
                .collect();
            clashes(&named)
        };
        let what = match req.kind {
            TransferKind::Sync => "sync",
            TransferKind::Push => verb(Direction::Push, false),
            TransferKind::Pull => verb(Direction::Pull, false),
        };
        let mut slot = lock(&self.transfer);
        if !slot.current(generation) {
            return;
        }
        self.ui.update(|s| {
            if let TransferState::Batch(b) = &mut s.transfer {
                for (item, why) in b.items.iter_mut().zip(&found) {
                    if let Some(why) = why {
                        item.state = ItemState::LeftOut(why.clone());
                        item.preview = None;
                    }
                }
                b.step = BatchStep::Ready;
            }
        });
        for (i, why) in found.into_iter().enumerate() {
            if why.is_some() {
                previews[i] = None;
            }
        }
        let left_out = self.left_out();
        slot.offer_batch(generation, conn, previews);
        drop(slot);
        for (name, why) in left_out {
            self.ui
                .warn(format!("Left {name} out of the {what}: {why}"));
        }
    }

    /// Ends a batch that can't go on, as a single transfer's failure does.
    fn fail_batch(&self, generation: u64, peer: &str, stopped: Stopped) {
        let slot = lock(&self.transfer);
        if slot.current(generation) {
            let said = stopped.said(peer);
            self.ui.error(format!(
                "Could not compare the projects with {peer}: {said}"
            ));
            self.ui
                .update(|s| s.transfer = TransferState::Failed(stopped));
        }
    }

    /// Names the projects this computer has not heard of yet as the other
    /// computer does. The window lists only projects it knows, so this is
    /// for one the other computer's last answer didn't include yet.
    async fn name_the_rest(&self, conn: &mut Connection, generation: u64) {
        let unnamed = match &self.ui.lock().transfer {
            TransferState::Batch(b) => b.items.iter().any(|i| i.name.is_empty()),
            _ => false,
        };
        if !unnamed {
            return;
        }
        let projects = match conn.request(&Request::Status).await {
            Ok(Response::Status { projects, .. }) => projects,
            _ => Vec::new(),
        };
        self.change_batch(generation, |b| {
            for item in b.items.iter_mut().filter(|i| i.name.is_empty()) {
                // Neither lists it: the start of its id tells it apart.
                let short = || format!("project {}", &item.project.to_string()[..8]);
                item.name = projects
                    .iter()
                    .find(|p| p.id == item.project)
                    .map_or_else(short, |p| p.name.clone());
            }
        });
    }

    /// Changes the batch the window shows, if it is still the one started
    /// as `generation`; false once the user moved on.
    pub(super) fn change_batch(&self, generation: u64, f: impl FnOnce(&mut Batch)) -> bool {
        let slot = lock(&self.transfer);
        if !slot.current(generation) {
            return false;
        }
        self.ui.update(|s| {
            if let TransferState::Batch(b) = &mut s.transfer {
                f(b);
            }
        });
        true
    }

    pub(super) fn item_names(&self) -> Vec<String> {
        match &self.ui.lock().transfer {
            TransferState::Batch(b) => b.items.iter().map(|i| i.name.clone()).collect(),
            _ => Vec::new(),
        }
    }

    /// The projects the batch leaves out, each with why.
    fn left_out(&self) -> Vec<(String, String)> {
        let TransferState::Batch(b) = &self.ui.lock().transfer else {
            return Vec::new();
        };
        b.items
            .iter()
            .filter_map(|i| match &i.state {
                ItemState::LeftOut(why) => Some((i.name.clone(), why.clone())),
                _ => None,
            })
            .collect()
    }
}

/// Whether the other computer answers over `conn`, and in step: after a
/// failure, an answer still owed to an earlier request would come first.
/// Bounded, as a stream out of step can leave a read waiting for bytes
/// that never come.
pub(super) async fn answers(conn: &mut Connection) -> bool {
    let asked = tokio::time::timeout(ANSWER_WAIT, conn.request(&Request::Status));
    matches!(asked.await, Ok(Ok(Response::Status { .. })))
}

/// Long enough for any computer still there to answer a status request.
const ANSWER_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// The way each project of an open sync preview went, so comparing it
/// again can say when one turns around.
fn ways(t: &TransferState) -> HashMap<ProjectId, Direction> {
    let TransferState::Batch(b) = t else {
        return HashMap::new();
    };
    if b.step != BatchStep::Ready {
        return HashMap::new();
    }
    let way = |i: &BatchItem| {
        let p = i.preview.as_ref().filter(|p| p.sync.is_some())?;
        Some((i.project, p.request.direction))
    };
    b.items.iter().filter_map(way).collect()
}

/// The direction asked of each project; a sync decides its own.
fn way(kind: TransferKind) -> Direction {
    match kind {
        TransferKind::Pull => Direction::Pull,
        TransferKind::Push | TransferKind::Sync => Direction::Push,
    }
}
