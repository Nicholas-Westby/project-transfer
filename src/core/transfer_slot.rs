//! Where a preview waits for its confirmation, with the connection that
//! built it, and where the UI moving on is noticed.

use crate::net::Connection;
use crate::transfer::{BatchRequest, Preview, TransferRequest};
use tokio_util::sync::CancellationToken;

/// The request behind the open preview as the user made it, for comparing
/// again. A matched project's preview names the other computer's id,
/// which this computer only takes on when the transfer runs.
#[derive(Clone)]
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
}

impl<C> Default for Slot<C> {
    fn default() -> Slot<C> {
        Slot {
            generation: 0,
            asked: None,
            ready: None,
            batch: None,
            cancel: None,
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

    pub(super) fn take_batch(&mut self) -> Option<(C, Vec<Option<Preview>>)> {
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

    pub(super) fn take_ready(&mut self) -> Option<(C, Preview)> {
        self.ready.take()
    }
}
