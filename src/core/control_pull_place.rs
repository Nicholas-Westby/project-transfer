//! The window's one place for a transfer, as a pull a program asked for
//! takes it and gives it back (`control_pull.rs`).

use super::state::TransferState;
use super::{BatchStep, Core, lock};
use crate::transfer::TransferRequest;
use tokio_util::sync::CancellationToken;

impl Core {
    /// Takes the window's place for a transfer, or says why it can't: a
    /// transfer its user has open is theirs to finish. A result they have
    /// yet to close gives way, as it would to a transfer of their own.
    pub(super) fn claim_transfer(
        &self,
        req: &TransferRequest,
    ) -> Result<(u64, CancellationToken), String> {
        let mut slot = lock(&self.transfer);
        {
            let s = self.ui.lock();
            let free = match &s.transfer {
                TransferState::Idle | TransferState::Finished(_) | TransferState::Failed(_) => true,
                TransferState::Batch(b) => matches!(b.step, BatchStep::Finished { .. }),
                _ => false,
            };
            if !free {
                return Err(match s.by_program {
                    Some(_) => "Another pull that a program asked for is under way on this \
                                computer. Wait for it to end, then ask again."
                        .into(),
                    None => "A transfer is open in the Project Transfer window on this \
                             computer. Finish or close it there, then ask again."
                        .into(),
                });
            }
        }
        slot.close();
        let stop = CancellationToken::new();
        slot.cancel = Some(stop.clone());
        self.stop_viewer();
        self.ui.update(|s| {
            s.transfer = TransferState::Preparing;
            s.file_view = None;
            s.by_program = Some(req.clone());
        });
        // As for a transfer its user starts: the check under way follows it.
        self.stop_checks();
        Ok((slot.generation(), stop))
    }

    /// Gives the window's place back, unless its user closed the pull
    /// while it compared, which gave it back already.
    pub(super) fn release_transfer(&self, generation: u64) {
        let mut slot = lock(&self.transfer);
        if !slot.current(generation) {
            return;
        }
        slot.cancel = None;
        slot.close();
        self.ui.update(|s| {
            s.transfer = TransferState::Idle;
            s.by_program = None;
        });
    }
}
