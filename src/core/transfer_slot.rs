//! Where a preview waits for its confirmation, with the connection that
//! built it, and where the UI moving on is noticed.

use super::control_pull_words::WhyStopped;
use crate::model::{FolderId, ProjectId};
use crate::net::Connection;
use crate::transfer::{BatchRequest, Preview, TransferRequest};
use tokio_util::sync::CancellationToken;

/// The request behind the open preview as the user made it, for comparing
/// again. A matched project's preview names the other computer's id,
/// which this computer only takes on when the transfer runs.
#[derive(Clone, PartialEq)]
pub(super) enum Asked {
    /// One project, and whether it was a sync.
    One(TransferRequest, bool),
    Batch(BatchRequest),
}

/// The preview and the connection that built it live together, so a
/// confirmed plan can only ever run over its own connection. Generic so the
/// bookkeeping can be tested without a network.
pub(super) struct Slot<C = Connection> {
    /// Bumped whenever the UI moves on, so late results are dropped.
    pub(super) generation: u64,
    pub(super) asked: Option<Asked>,
    ready: Option<(C, Preview)>,
    /// A compared batch: the connection that compared it, and each
    /// project's preview in the batch's order, None for one left out.
    batch: Option<(C, Vec<Option<Preview>>)>,
    pub(super) cancel: Option<CancellationToken>,
    /// What stopped a transfer a program asked for, which `cancel` stops.
    pub(super) why: Option<WhyStopped>,
    /// Lines ticked or unticked in the open preview, oldest first, so that
    /// comparing it again doesn't undo them.
    choices: Vec<Choice>,
}

/// A line of a preview ticked or unticked: its project, folder and path.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Choice {
    pub(super) project: ProjectId,
    pub(super) folder: FolderId,
    pub(super) rel: String,
    pub(super) ticked: bool,
}

impl Choice {
    /// Makes the choice in `p`, if it is about `p`'s project.
    pub(super) fn apply(&self, p: &mut Preview) {
        if p.request.project != self.project {
            return;
        }
        if let Some(f) = p.folders.iter_mut().find(|f| f.folder == self.folder) {
            if self.ticked {
                f.unticked.remove(&self.rel);
            } else {
                f.unticked.insert(self.rel.clone());
            }
        }
    }
}

impl<C> Default for Slot<C> {
    fn default() -> Slot<C> {
        Slot {
            generation: 0,
            asked: None,
            ready: None,
            batch: None,
            cancel: None,
            why: None,
            choices: Vec::new(),
        }
    }
}

impl<C> Slot<C> {
    /// Forgets any preview and returns the generation a new one must match.
    pub(super) fn reset(&mut self) -> u64 {
        self.generation += 1;
        self.ready = None;
        self.batch = None;
        self.generation
    }

    /// Notes the request behind the next preview. Lines ticked or unticked
    /// stay only while it is the same request, compared again.
    pub(super) fn ask(&mut self, asked: Asked) {
        if self.asked.as_ref() != Some(&asked) {
            self.choices.clear();
        }
        self.asked = Some(asked);
    }

    /// Forgets the request and its choices once the preview is closed.
    pub(super) fn close(&mut self) {
        self.reset();
        self.asked = None;
        self.choices.clear();
    }

    /// Records a line ticked or unticked, and makes the choice in the
    /// preview waiting here.
    pub(super) fn choose(&mut self, c: Choice) {
        if let Some((_, p)) = &mut self.ready {
            c.apply(p);
        }
        for p in self
            .batch
            .iter_mut()
            .flat_map(|(_, ps)| ps.iter_mut().flatten())
        {
            c.apply(p);
        }
        let same = |o: &Choice| (o.project, o.folder, &o.rel) == (c.project, c.folder, &c.rel);
        self.choices.retain(|o| !same(o));
        self.choices.push(c);
    }

    /// Makes the choices so far in a new preview of the same request.
    pub(super) fn apply_choices(&self, p: &mut Preview) {
        for c in &self.choices {
            c.apply(p);
        }
    }

    /// Whether nothing moved on since `generation` started.
    pub(super) fn current(&self, generation: u64) -> bool {
        self.generation == generation
    }

    pub(super) fn generation(&self) -> u64 {
        self.generation
    }

    /// Keeps a compared batch only if nothing moved on since it started.
    pub(super) fn offer_batch(
        &mut self,
        generation: u64,
        conn: C,
        previews: Vec<Option<Preview>>,
    ) -> bool {
        if generation != self.generation {
            return false;
        }
        self.batch = Some((conn, previews));
        true
    }

    /// The confirmed batch, to run; its choices are made.
    pub(super) fn take_batch(&mut self) -> Option<(C, Vec<Option<Preview>>)> {
        self.choices.clear();
        self.batch.take()
    }

    pub(super) fn has_batch(&self) -> bool {
        self.batch.is_some()
    }

    /// Keeps a finished preview only if nothing moved on since it started.
    pub(super) fn offer(&mut self, generation: u64, conn: C, preview: Preview) -> bool {
        if generation != self.generation {
            return false;
        }
        self.ready = Some((conn, preview));
        true
    }

    /// The confirmed preview, to run; its choices are made.
    pub(super) fn take_ready(&mut self) -> Option<(C, Preview)> {
        self.choices.clear();
        self.ready.take()
    }
}
