//! Transfers that run aside of the window, with no place in it and no
//! sheet: the passes of a continuous push or pull, and whatever else moves
//! files with nobody looking on. One runs at a time over all projects, so
//! that no two of them write at once, and none while a transfer has the
//! window's place: that one goes first, and stops the one under way.

use super::{BatchStep, Core, TransferState, lock};
use std::sync::Mutex;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// How long a transfer in the window waits for the one that gives way to it.
/// One that hangs then hangs beside it.
const WITHIN: Duration = Duration::from_secs(2);
/// How often one that waits looks whether the window's place is empty.
const LOOKS: Duration = Duration::from_millis(300);

#[derive(Default)]
pub(super) struct Aside {
    /// Held by the one under way.
    turn: tokio::sync::Mutex<()>,
    /// Of the one under way, or of the last one.
    gives_way: Mutex<CancellationToken>,
}

/// The turn to run one, until this is dropped.
pub(super) struct Turn<'a>(#[expect(dead_code)] tokio::sync::MutexGuard<'a, ()>);

/// What keeps one from its turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Behind {
    /// A transfer in the window.
    Window,
    /// Another one aside of it.
    Aside,
}

impl Core {
    /// Waits for the turn, and for the window's place to be empty. `waits`
    /// is told what for, each time that is something else. `gives_way` is
    /// cancelled once a transfer takes the window's place while the turn
    /// lasts: this one stops then, and can ask for a turn again.
    pub(super) async fn turn_aside(
        &self,
        gives_way: CancellationToken,
        mut waits: impl FnMut(Behind),
    ) -> Turn<'_> {
        let mut told = None;
        let mut tell = |behind| {
            if told.replace(behind) != Some(behind) {
                waits(behind);
            }
        };
        loop {
            let turn = match self.aside.turn.try_lock() {
                Ok(turn) => turn,
                Err(_) => {
                    tell(Behind::Aside);
                    self.aside.turn.lock().await
                }
            };
            if self.aside_begins(&gives_way) {
                return Turn(turn);
            }
            // Not held meanwhile, or the transfer would wait for it.
            drop(turn);
            tell(Behind::Window);
            tokio::time::sleep(LOOKS).await;
        }
    }

    /// Has a transfer in the window stop the one that begins now. False while
    /// one has the window's place. Looked at with that place held, so that a
    /// transfer that takes it either is seen here or finds this one to stop.
    fn aside_begins(&self, gives_way: &CancellationToken) -> bool {
        let _place = lock(&self.transfer);
        let free = self.ui.lock().transfer.leaves_room();
        if free {
            *lock(&self.aside.gives_way) = gives_way.clone();
        }
        free
    }

    /// Stops the one under way, for a transfer that just took the window's
    /// place and still holds the lock of it.
    pub(super) fn give_way(&self) {
        lock(&self.aside.gives_way).cancel();
    }

    /// Waits until the one that gave way is gone, before the transfer in the
    /// window reads anything: it would find files half way.
    pub(super) async fn aside_gone(&self) {
        let _ = tokio::time::timeout(WITHIN, self.aside.turn.lock()).await;
    }
}

impl TransferState {
    /// Whether the window's place is empty. What a transfer came to can stay
    /// open all day, and keeps nothing else from going on.
    pub(super) fn leaves_room(&self) -> bool {
        match self {
            TransferState::Idle | TransferState::Finished(_) | TransferState::Failed(_) => true,
            TransferState::Batch(b) => matches!(b.step, BatchStep::Finished { .. }),
            _ => false,
        }
    }
}
