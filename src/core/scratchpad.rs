//! Only the authenticated local API and the window can edit or read
//! notes. Network delivery appends an independent, receiver-owned copy.
use super::{Core, lock};
use crate::control::{http::Reply, transfer_pick::computer};
use crate::model::InstanceId;
use crate::protocol::{Request, Response};
use crate::scratchpad::{CHANGED, Change, Delivery, Done, Entry, MAX_NOTES, Note};
use crate::transfer::projects::now_ms;
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;

const FULL: &str = "The scratchpad is full. Clear a note first.";
const FULL_THERE: &str = "The other computer's scratchpad is full. Clear a note there first.";
const MISSING: &str = "That note is gone. Refresh the scratchpad.";
type Problem = (u16, String);

fn problem(code: u16, why: &str) -> Problem {
    (code, why.to_owned())
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
enum Body {
    Save {
        id: Option<Uuid>,
        name: String,
        text: String,
    },
    Clear {
        id: Uuid,
    },
    Send {
        computer: String,
        name: String,
        text: String,
    },
}

impl Core {
    pub(super) fn notes_reply(&self) -> Reply {
        let notes = self.ui.lock().scratchpad.clone();
        Reply::json(200, &json!({ "notes": notes.as_ref() }))
    }

    pub(super) async fn note_reply(&self, bytes: &[u8]) -> Reply {
        let Ok(body) = serde_json::from_slice::<Body>(bytes) else {
            return Reply::error(
                400,
                "Use save, send or clear with the fields in GET /v1/help.",
            );
        };
        let change = match body {
            Body::Save { id, name, text } => Change::Save(id, Note { name, text }),
            Body::Clear { id } => Change::Clear(id),
            Body::Send {
                computer: who,
                name,
                text,
            } => {
                let peers = self.shared.peers.read().await;
                let peer = match computer(&peers, Some(&who)) {
                    Ok(p) => p.id,
                    Err(e) => return e,
                };
                Change::Send(peer, Note { name, text })
            }
        };
        match self.change_note(change).await {
            Ok(Done::Saved(id)) => Reply::json(200, &json!({"id":id, "saved":true})),
            Ok(Done::Cleared) => Reply::json(200, &json!({"cleared":true})),
            Ok(Done::Sent) => Reply::json(200, &json!({"delivered":true})),
            Err((code, why)) => Reply::error(code, why),
        }
    }

    pub(super) fn edit_scratchpad(&self, request: Uuid, change: Change) {
        let core = self.clone();
        tokio::spawn(async move {
            let result = core.change_note(change).await.map_err(|(_, why)| why);
            core.ui
                .update(|s| s.scratch_result = Some((request, result)));
        });
    }

    async fn change_note(&self, change: Change) -> Result<Done, Problem> {
        match change {
            Change::Clear(id) => self.ui.update(|s| {
                let i = s
                    .scratchpad
                    .iter()
                    .position(|e| e.id == id)
                    .ok_or_else(|| problem(404, MISSING))?;
                Arc::make_mut(&mut s.scratchpad).remove(i);
                Ok(Done::Cleared)
            }),
            Change::ClearAll(shown) => self.ui.update(|s| {
                // Every write goes through Arc::make_mut. Holding the list
                // from the question catches even an edit in the same ms.
                if !Arc::ptr_eq(&shown, &s.scratchpad) {
                    return Err(problem(409, CHANGED));
                }
                s.scratchpad = Arc::default();
                Ok(Done::Cleared)
            }),
            Change::Save(id, note) => {
                let note = note.checked().map_err(|e| (400, e))?;
                self.save_note(id, note, None).map(Done::Saved)
            }
            Change::Send(peer, note) => {
                let note = note.checked().map_err(|e| (400, e))?;
                let sent = self.send_note(peer, note);
                let waited = tokio::time::timeout(Duration::from_secs(15), sent).await;
                let late = "No reply after 15 seconds. Check the other scratchpad before retrying.";
                waited.map_err(|_| problem(504, late))?
            }
        }
    }

    fn save_note(
        &self,
        id: Option<Uuid>,
        note: Note,
        sender: Option<(InstanceId, String)>,
    ) -> Result<Uuid, Problem> {
        self.ui.update(|s| {
            // Refused before the list is touched: one that nothing changed
            // stays the list that a question about clearing it holds.
            let at = |id| s.scratchpad.iter().position(|e| e.id == id);
            let known = match id {
                Some(id) => Some(at(id).ok_or_else(|| problem(404, MISSING))?),
                None if s.scratchpad.len() >= MAX_NOTES => return Err(problem(409, FULL)),
                None => None,
            };
            let entries = Arc::make_mut(&mut s.scratchpad);
            if let Some(at) = known {
                let entry = &mut entries[at];
                // What its user changed here is no longer what the other
                // computer sent, so it no longer shows under that name.
                if entry.note != note {
                    (entry.from, entry.sender) = (None, None);
                }
                entry.note = note;
                entry.at_ms = now_ms();
                return Ok(entry.id);
            }
            let id = Uuid::new_v4();
            let (from, sender) = sender.unzip();
            entries.insert(
                0,
                Entry {
                    id,
                    from,
                    sender,
                    at_ms: now_ms(),
                    note,
                },
            );
            Ok(id)
        })
    }

    async fn send_note(&self, peer: InstanceId, note: Note) -> Result<Done, Problem> {
        let unreachable = || {
            let why = "Could not reach the paired computer. Check that Project Transfer is \
                       running there.";
            problem(502, why)
        };
        let mut conn = self.connect(peer).await.map_err(|_| unreachable())?;
        match conn.request(&Request::Status).await {
            Ok(Response::Status {
                scratchpad: true, ..
            }) => {}
            Ok(Response::Status { .. }) => {
                let why = "Update Project Transfer on the receiving computer to use Scratchpad.";
                return Err(problem(502, why));
            }
            _ => return Err(unreachable()),
        }
        let peers = self.shared.peers.read().await;
        if !peers.iter().any(|p| p.id == peer && !p.must_pair_again()) {
            let why = "That computer is no longer paired. Pair it again first.";
            return Err(problem(403, why));
        }
        drop(peers);
        let (code, why) = match conn.request(&Request::Scratchpad(note)).await {
            Ok(Response::Scratchpad(Delivery::Received(_))) => return Ok(Done::Sent),
            Ok(Response::Scratchpad(Delivery::Disabled)) => (
                403,
                "The other computer has turned off scratchpad delivery in Settings.",
            ),
            Ok(Response::Scratchpad(Delivery::Full)) => (409, FULL_THERE),
            Ok(Response::Scratchpad(Delivery::Later(_))) => {
                (429, "Too many notes. Try again in a minute.")
            }
            // This computer held the note to its own rule first, so the
            // other one runs a version whose rule differs.
            Ok(Response::Scratchpad(Delivery::Invalid)) => (
                400,
                "The other computer's version of Project Transfer doesn't take this note. \
                 Update both computers and try again.",
            ),
            _ => (
                502,
                "Delivery was not confirmed. Check the other scratchpad before retrying.",
            ),
        };
        Err(problem(code, why))
    }

    pub(super) async fn receive_note(
        &self,
        from: InstanceId,
        fingerprint: &str,
        note: Note,
    ) -> Response {
        let peers = self.shared.peers.read().await;
        let Some(peer) = peers
            .iter()
            .find(|p| p.id == from && p.fingerprint == fingerprint)
        else {
            return Response::Refused {
                reason: crate::net::UNPAIRED.into(),
            };
        };
        let settings = self.shared.settings.read().await;
        let result = if settings.block_scratchpad {
            Delivery::Disabled
        } else if let Ok(note) = note.checked() {
            match lock(&self.scratchpad_limits).admit(from, Instant::now()) {
                Err(seconds) => Delivery::Later(seconds),
                Ok(()) => match self.save_note(None, note, Some((from, peer.name.clone()))) {
                    Ok(id) => Delivery::Received(id),
                    Err(_) => Delivery::Full,
                },
            }
        } else {
            Delivery::Invalid
        };
        Response::Scratchpad(result)
    }
}
