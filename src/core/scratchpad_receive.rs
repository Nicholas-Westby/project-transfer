//! A note that a paired computer sends: whether it may add one now, or
//! put it in the place of one it sent, and doing so. Nothing else of the
//! scratchpad is within its reach.
use super::scratchpad::Write;
use super::{Core, lock};
use crate::model::InstanceId;
use crate::protocol::Response;
use crate::scratchpad::files::Attached;
use crate::scratchpad::{Author, Delivery, MAX_NOTES, Note};
use std::time::Instant;
use uuid::Uuid;

impl Core {
    /// `note` as it is kept here, if `from` may add it now or put it in the
    /// place of `replaces`, or the answer that turns it away. It counts
    /// towards what that computer may send.
    pub(super) async fn admit_note(
        &self,
        from: InstanceId,
        fingerprint: &str,
        note: Note,
        files: bool,
        replaces: Option<Uuid>,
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
        // is written.
        let all = self.ui.lock().scratchpad.clone();
        match replaces {
            Some(id) if !all.iter().any(|e| e.id == id && e.origin == Some(from)) => {
                no(Delivery::Missing)
            }
            None if all.len() >= MAX_NOTES => no(Delivery::Full),
            _ => Ok(note),
        }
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

    /// Writes a note that `admit_note` let in, once its files are here. They
    /// may have taken minutes, so what lets it in is asked again.
    pub(super) async fn keep_note(
        &self,
        from: InstanceId,
        fingerprint: &str,
        note: Note,
        files: Vec<Attached>,
        replaces: Option<Uuid>,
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
        let written = self.write_note(Write {
            to: replaces,
            read: None,
            by: Author::Computer {
                id: from,
                name: peer.name.clone(),
            },
            note,
            files,
        });
        Response::Scratchpad(match written {
            Ok((id, _)) => Delivery::Received(id),
            Err(_) if replaces.is_some() => Delivery::Missing,
            Err(_) => Delivery::Full,
        })
    }

    pub(super) async fn receive_note(
        &self,
        from: InstanceId,
        fingerprint: &str,
        note: Note,
    ) -> Response {
        match self.admit_note(from, fingerprint, note, false, None).await {
            Ok(note) => self.keep_note(from, fingerprint, note, vec![], None).await,
            Err(no) => *no,
        }
    }
}
