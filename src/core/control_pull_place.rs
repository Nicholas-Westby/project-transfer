//! The window's one place for a transfer, as a pull or push a program
//! asked for takes it and gives it back (`control_unattended.rs`).

use super::control_pull_words::WhyStopped;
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
        why: &WhyStopped,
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
                    Some(_) => "Another transfer that a program asked for is under way on \
                                this computer. Wait for it to end, then ask again."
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
        slot.why = Some(why.clone());
        // No preview is open, so a file that shows was opened on a project's
        // page: it stays with whoever reads it.
        self.ui.update(|s| {
            s.transfer = TransferState::Preparing;
            s.by_program = Some(req.clone());
        });
        // As for a transfer its user starts: what is under way follows it.
        self.stop_checks();
        self.give_way();
        Ok((slot.generation(), stop))
    }

    /// Gives the window's place back, unless its user closed the transfer
    /// while it compared, which gave it back already.
    pub(super) fn release_transfer(&self, generation: u64) {
        let mut slot = lock(&self.transfer);
        if !slot.current(generation) {
            return;
        }
        slot.cancel = None;
        slot.why = None;
        slot.close();
        self.ui.update(|s| {
            s.transfer = TransferState::Idle;
            s.by_program = None;
        });
    }

    /// Stops a transfer a program asked for, as Cancel in the window
    /// would, once its user lets programs transfer no more.
    pub(super) fn stop_programs_transfer(&self) {
        let slot = lock(&self.transfer);
        if self.ui.lock().by_program.is_none() {
            return;
        }
        if let (Some(why), Some(stop)) = (&slot.why, &slot.cancel) {
            why.turned_off();
            stop.cancel();
        }
    }
}
