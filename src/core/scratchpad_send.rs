//! Sending a copy of a note to a paired computer, which adds it there or
//! puts it in the place of one it got from here.
use super::scratchpad::{Problem, problem};
use super::{Core, lock};
use crate::model::InstanceId;
use crate::net::Connection;
use crate::protocol::{Request, Response};
use crate::scratchpad::files::Attached;
use crate::scratchpad::{Delivery, Done, MAX_NOTES, Note};
use crate::transfer::projects::now_ms;
use std::time::Duration;
use uuid::Uuid;

const FULL_THERE: &str = "The other computer's scratchpad is full. Clear a note there first.";
pub(super) const UNSURE: &str =
    "Delivery was not confirmed. Check the other scratchpad before retrying.";
const NOT_THERE: &str = "The other computer has no such note from this one. It may have been \
                         cleared. Send this one without replaces to add it.";

/// A copy of a note for the computer `to`.
pub(super) struct Copy {
    pub to: InstanceId,
    pub note: Note,
    pub files: Vec<Attached>,
    /// The note there whose place it takes, by the id that computer gave it.
    pub replaces: Option<Uuid>,
}

/// A note that a program here sent, by its id on the other computer.
#[derive(Clone, Debug)]
pub(super) struct SentNote {
    pub id: Uuid,
    pub to: InstanceId,
    pub name: String,
    pub at_ms: i64,
}

/// What a copy asks of the computer it goes to.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Takes {
    Text,
    Files,
    Replacement,
}

impl Core {
    /// `asked` is what the window asked by; None for a program.
    pub(super) async fn send_copy(&self, copy: Copy, asked: Option<Uuid>) -> Result<Done, Problem> {
        let some = !copy.files.is_empty();
        let note = copy.note.named_for(&copy.files).checked_with(some);
        let note = note.map_err(|e| (400, e))?;
        let (to, replaces, name) = (copy.to, copy.replaces, note.name.clone());
        let sent = if some || replaces.is_some() {
            self.send_with_files(Copy { note, ..copy }, asked).await
        } else {
            let sent = self.send_note(to, note);
            let waited = tokio::time::timeout(Duration::from_secs(15), sent).await;
            let late = "No reply after 15 seconds. Check the other scratchpad before retrying.";
            waited.map_err(|_| problem(504, late))?
        };
        if asked.is_none() {
            self.note_sent(to, replaces, name, &sent);
        }
        sent
    }

    /// Keeps the ids of the notes that programs sent, as one may ask for
    /// them later to replace its note.
    fn note_sent(
        &self,
        to: InstanceId,
        replaces: Option<Uuid>,
        name: String,
        sent: &Result<Done, Problem>,
    ) {
        let mut all = lock(&self.notes_sent);
        let its = |n: &SentNote| Some(n.id) == replaces && n.to == to;
        match sent {
            Ok(Done::Sent(id, _)) => {
                all.retain(|n| !its(n));
                let sent = SentNote {
                    id: *id,
                    to,
                    name,
                    at_ms: now_ms(),
                };
                all.insert(0, sent);
                all.truncate(MAX_NOTES);
            }
            Err((_, why)) if why == NOT_THERE => all.retain(|n| !its(n)),
            _ => {}
        }
    }

    /// A connection to `peer`, which takes what is to be sent.
    pub(super) async fn note_line(
        &self,
        peer: InstanceId,
        takes: Takes,
    ) -> Result<Connection, Problem> {
        let unreachable = || {
            let why = "Could not reach the paired computer. Check that Project Transfer is \
                       running there.";
            problem(502, why)
        };
        let mut conn = self.connect(peer).await.map_err(|_| unreachable())?;
        let Ok(Response::Status {
            scratchpad,
            scratchpad_files,
            scratchpad_replace,
            ..
        }) = conn.request(&Request::Status).await
        else {
            return Err(unreachable());
        };
        let lacks = match takes {
            _ if !scratchpad => Some("to use Scratchpad"),
            Takes::Files if !scratchpad_files => Some("to send it files"),
            Takes::Replacement if !scratchpad_replace => Some("to replace a note there"),
            _ => None,
        };
        if let Some(what) = lacks {
            let why = format!("Update Project Transfer on the receiving computer {what}.");
            return Err((502, why));
        }
        let peers = self.shared.peers.read().await;
        if !peers.iter().any(|p| p.id == peer && !p.must_pair_again()) {
            let why = "That computer is no longer paired. Pair it again first.";
            return Err(problem(403, why));
        }
        Ok(conn)
    }

    async fn send_note(&self, peer: InstanceId, note: Note) -> Result<Done, Problem> {
        let mut conn = self.note_line(peer, Takes::Text).await?;
        let answer = conn.request(&Request::Scratchpad(note)).await;
        let answer = answer.map_err(|_| problem(502, UNSURE))?;
        delivered(answer).map(|id| Done::Sent(id, 0))
    }
}

/// The note's id on the other computer, or what to do.
pub(super) fn delivered(answer: Response) -> Result<Uuid, Problem> {
    let (code, why) = match answer {
        Response::Scratchpad(Delivery::Received(id)) => return Ok(id),
        Response::Scratchpad(Delivery::Refused(why)) => {
            return Err((409, crate::plain::line(&why)));
        }
        Response::Refused { reason } => return Err((403, crate::plain::line(&reason))),
        Response::Scratchpad(Delivery::Disabled) => (
            403,
            "The other computer has turned off scratchpad delivery in Settings.",
        ),
        Response::Scratchpad(Delivery::Full) => (409, FULL_THERE),
        Response::Scratchpad(Delivery::Missing) => (404, NOT_THERE),
        Response::Scratchpad(Delivery::Later(_)) => (429, "Too many notes. Try again in a minute."),
        // This computer held the note to its own rule first, so the
        // other one runs a version whose rule differs.
        Response::Scratchpad(Delivery::Invalid) => (
            400,
            "The other computer's version of Project Transfer doesn't take this note. \
             Update both computers and try again.",
        ),
        _ => (502, UNSURE),
    };
    Err(problem(code, why))
}
