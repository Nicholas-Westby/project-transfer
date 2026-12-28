//! A note that a paired computer sends: whether it may add one now, and
//! adding it. Nothing else of the scratchpad is within its reach.
use super::{Core, lock};
use crate::model::InstanceId;
use crate::protocol::Response;
use crate::scratchpad::files::Attached;
use crate::scratchpad::{Delivery, MAX_NOTES, Note};
use std::time::Instant;

impl Core {
    /// `note` as it is kept here, if `from` may add it now, or the answer
    /// that turns it away. It counts towards what that computer may send.
    pub(super) async fn admit_note(
        &self,
        from: InstanceId,
        fingerprint: &str,
        note: Note,
        files: bool,
    ) -> Result<Note, Box<Response>> {
        self.note_sender(from, fingerprint).await?;
        let no = |why| Err(Box::new(Response::Scratchpad(why)));
        if self.shared.settings.read().await.block_scratchpad {
            return no(Delivery::Disabled);
        }
        let Ok(note) = note.checked_with(files) else {
            return no(Delivery::Invalid);
        };
        if let Err(seconds) = lock(&self.scratchpad_limits).admit(from, Instant::now()) {
            return no(Delivery::Later(seconds));
        }
        // Said before any file travels; it is looked at again as the note
        // is added.
        if self.ui.lock().scratchpad.len() >= MAX_NOTES {
            return no(Delivery::Full);
        }
        Ok(note)
    }

    /// Whether `from` is paired and its notes are let in.
    pub(super) async fn takes_notes(&self, from: InstanceId, fingerprint: &str) -> bool {
        self.note_sender(from, fingerprint).await.is_ok()
            && !self.shared.settings.read().await.block_scratchpad
    }

    /// The name of the paired computer `from`, or the answer for one that
    /// isn't paired.
    async fn note_sender(
        &self,
        from: InstanceId,
        fingerprint: &str,
    ) -> Result<String, Box<Response>> {
        let peers = self.shared.peers.read().await;
        let mut paired = peers.iter();
        let peer = paired.find(|p| p.id == from && p.fingerprint == fingerprint);
        let no = || Response::Refused {
            reason: crate::net::UNPAIRED.into(),
        };
        peer.map(|p| p.name.clone()).ok_or_else(|| Box::new(no()))
    }

    /// Adds a note that `admit_note` let in, once its files are here. They
    /// may have taken minutes, so what lets it in is asked again.
    pub(super) async fn keep_note(
        &self,
        from: InstanceId,
        fingerprint: &str,
        note: Note,
        files: Vec<Attached>,
    ) -> Response {
        // Held until the note is in: unpairing then clears it with the rest.
        let peers = self.shared.peers.read().await;
        let mut paired = peers.iter();
        let peer = paired.find(|p| p.id == from && p.fingerprint == fingerprint);
        let Some(peer) = peer else {
            return Response::Refused {
                reason: crate::net::UNPAIRED.into(),
            };
        };
        if self.shared.settings.read().await.block_scratchpad {
            return Response::Scratchpad(Delivery::Disabled);
        }
        let sender = Some((from, peer.name.clone()));
        Response::Scratchpad(match self.save_note(None, note, files, sender) {
            Ok(id) => Delivery::Received(id),
            Err(_) => Delivery::Full,
        })
    }

    pub(super) async fn receive_note(
        &self,
        from: InstanceId,
        fingerprint: &str,
        note: Note,
    ) -> Response {
        match self.admit_note(from, fingerprint, note, false).await {
            Ok(note) => self.keep_note(from, fingerprint, note, Vec::new()).await,
            Err(no) => *no,
        }
    }
}
