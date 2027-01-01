//! What changes here once a pairing went through. Each of two computers can
//! ask the other one, and a request can wait in Inbox while the other goes
//! through: then there is nothing left to answer, and nobody is told that a
//! pairing failed. A request of a third computer goes on waiting.

use super::state::{PairState, PromptState};
use super::{Core, lock};
use crate::model::{InstanceId, Peer};

impl Core {
    /// Paired with `peer`, which this computer asked if `asked_here`.
    pub(super) async fn paired(&self, peer: Peer, asked_here: bool) {
        lock(&self.heard).paired();
        match asked_here {
            true => self.drop_request_of(peer.id),
            false => self.accepted_request_of(peer.id),
        }
        self.sync_peers().await;
        self.ui.info(format!("Paired with {}.", peer.name));
        let selected = self.ui.lock().selected_peer;
        if selected == Some(peer.id) {
            // Paired again, it shows as online without a wait.
            self.poll_now.notify_one();
        } else if selected.is_none()
            && let Err(e) = self.select_peer(peer.id).await
        {
            self.ui.error(format!("{e:#}"));
        }
    }

    /// The request of `peer` went through, so the one that this computer
    /// made of it closes. That one is left to end by itself: the other
    /// computer turns it down as it hears the same.
    fn accepted_request_of(&self, peer: InstanceId) {
        let asked = lock(&self.outgoing).as_ref().is_some_and(|o| o.to == peer);
        let was_it = self.ui.update(|s| {
            s.pairing.take_if(|p| asked && p.state != PairState::Done);
            let prompt = s.pair_prompt.as_mut().filter(|p| p.from_id == peer);
            prompt.map(|p| p.state = PromptState::Done).is_some()
        });
        if was_it {
            lock(&self.incoming).take();
        }
    }

    /// This computer's request went through, so the one of `peer` goes.
    fn drop_request_of(&self, peer: InstanceId) {
        let its = self.ui.update(|s| {
            s.pair_prompt
                .take_if(|p| p.from_id == peer && p.state != PromptState::Done)
        });
        // Dropped unanswered, or else no longer waited for.
        if let Some(p) = its
            && let Some(i) = lock(&self.incoming).take()
            && p.state == PromptState::Waiting
        {
            i.cancel.notify_one();
        }
    }
}
