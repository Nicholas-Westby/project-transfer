//! Only the authenticated local API and the window can edit or read
//! notes. Network delivery appends an independent, receiver-owned copy.
use super::Core;
use crate::control::{http::Reply, transfer_pick::computer};
use crate::model::InstanceId;
use crate::net::Connection;
use crate::protocol::{Request, Response};
use crate::scratchpad::files::Attached;
use crate::scratchpad::{CHANGED, Change, Delivery, Done, Entry, MAX_NOTES, Note};
use crate::transfer::projects::now_ms;
use serde::Deserialize;
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

const FULL: &str = "The scratchpad is full. Clear a note first.";
const FULL_THERE: &str = "The other computer's scratchpad is full. Clear a note there first.";
pub(super) const UNSURE: &str =
    "Delivery was not confirmed. Check the other scratchpad before retrying.";
const MISSING: &str = "That note is gone. Refresh the scratchpad.";
pub(super) type Problem = (u16, String);

pub(super) fn problem(code: u16, why: &str) -> Problem {
    (code, why.to_owned())
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
enum Body {
    Save {
        id: Option<Uuid>,
        name: String,
        text: Option<String>,
        files: Option<Vec<PathBuf>>,
    },
    Clear {
        id: Uuid,
    },
    Send {
        computer: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        text: String,
        #[serde(default)]
        files: Vec<PathBuf>,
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
            Body::Save {
                id,
                name,
                text,
                files,
            } => {
                // Those the note has already stay unless a list is given.
                let old = self.note_files(id);
                let files = match files.map(|all| looked(all, &old)).transpose() {
                    Ok(files) => files.unwrap_or(old),
                    Err(why) => return Reply::error(400, why),
                };
                // Left out, it stays, or a new name would cost the text.
                let text = text.unwrap_or_else(|| self.note_text(id));
                Change::Save(id, Note { name, text }, files)
            }
            Body::Clear { id } => Change::Clear(id),
            Body::Send {
                computer: who,
                name,
                text,
                files,
            } => {
                let files = match looked(files, &[]) {
                    Ok(files) => files,
                    Err(why) => return Reply::error(400, why),
                };
                let peers = self.shared.peers.read().await;
                let peer = match computer(&peers, Some(&who)) {
                    Ok(p) => p.id,
                    Err(e) => return e,
                };
                Change::Send(peer, Note { name, text }, files)
            }
        };
        let going = match &change {
            Change::Clear(id) => self.going(*id),
            _ => None,
        };
        match self.change_note(change, None).await {
            Ok(Done::Saved(id)) => Reply::json(200, &json!({"id":id, "saved":true})),
            Ok(Done::Cleared) => {
                super::scratchpad_files::gone(going).await;
                Reply::json(200, &json!({"cleared":true}))
            }
            Ok(Done::Sent(links)) => {
                let mut said = json!({"delivered":true});
                if links > 0 {
                    said["links_left_out"] = json!(links);
                }
                Reply::json(200, &said)
            }
            Ok(Done::Copied(..) | Done::Stopped) => Reply::json(200, &json!({})),
            Err((code, why)) => Reply::error(code, why),
        }
    }

    pub(super) fn edit_scratchpad(&self, request: Uuid, change: Change) {
        let core = self.clone();
        tokio::spawn(async move {
            let result = core
                .change_note(change, Some(request))
                .await
                .map_err(|(_, why)| why);
            core.ui
                .update(|s| s.scratch_result = Some((request, result)));
        });
    }

    async fn change_note(&self, change: Change, asked: Option<Uuid>) -> Result<Done, Problem> {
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
            Change::Save(id, note, files) => {
                let note = note.named_for(&files).checked_with(!files.is_empty());
                let note = note.map_err(|e| (400, e))?;
                self.save_note(id, note, files, None).map(Done::Saved)
            }
            Change::CopyFiles(files, to) => self.copy_note_files(files, to).await,
            Change::Send(peer, note, files) => {
                let note = note.named_for(&files).checked_with(!files.is_empty());
                let note = note.map_err(|e| (400, e))?;
                if !files.is_empty() {
                    return self.send_with_files(peer, note, files, asked).await;
                }
                let sent = self.send_note(peer, note);
                let waited = tokio::time::timeout(Duration::from_secs(15), sent).await;
                let late = "No reply after 15 seconds. Check the other scratchpad before retrying.";
                waited.map_err(|_| problem(504, late))?
            }
        }
    }

    pub(super) fn save_note(
        &self,
        id: Option<Uuid>,
        note: Note,
        files: Vec<Attached>,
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
                if entry.note != note || entry.files != files {
                    (entry.from, entry.sender) = (None, None);
                }
                (entry.note, entry.files) = (note, files);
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
                    files,
                },
            );
            Ok(id)
        })
    }

    /// A connection to `peer`, which takes notes, and ones with `files` if
    /// asked.
    pub(super) async fn note_line(
        &self,
        peer: InstanceId,
        files: bool,
    ) -> Result<Connection, Problem> {
        let unreachable = || {
            let why = "Could not reach the paired computer. Check that Project Transfer is \
                       running there.";
            problem(502, why)
        };
        let mut conn = self.connect(peer).await.map_err(|_| unreachable())?;
        match conn.request(&Request::Status).await {
            Ok(Response::Status {
                scratchpad: true,
                scratchpad_files,
                ..
            }) if scratchpad_files || !files => {}
            Ok(Response::Status {
                scratchpad: true, ..
            }) => {
                let why = "Update Project Transfer on the receiving computer to send it files.";
                return Err(problem(502, why));
            }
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
        Ok(conn)
    }

    async fn send_note(&self, peer: InstanceId, note: Note) -> Result<Done, Problem> {
        let mut conn = self.note_line(peer, false).await?;
        let answer = conn.request(&Request::Scratchpad(note)).await;
        let answer = answer.map_err(|_| problem(502, UNSURE))?;
        delivered(answer).map(|()| Done::Sent(0))
    }

    /// The text of the note `id` here, if there is one.
    fn note_text(&self, id: Option<Uuid>) -> String {
        let s = self.ui.lock();
        let note = s.scratchpad.iter().find(|e| Some(e.id) == id);
        note.map(|e| e.note.text.clone()).unwrap_or_default()
    }

    /// The files of the note `id` here.
    fn note_files(&self, id: Option<Uuid>) -> Vec<Attached> {
        let s = self.ui.lock();
        let note = s.scratchpad.iter().find(|e| Some(e.id) == id);
        note.map(|e| e.files.clone()).unwrap_or_default()
    }
}

/// The files at `paths`; one that a note has already is that one, with
/// what keeps it here.
fn looked(paths: Vec<PathBuf>, old: &[Attached]) -> Result<Vec<Attached>, String> {
    let one = |p: PathBuf| match old.iter().find(|a| a.path == p) {
        Some(a) => Ok(a.clone()),
        None => Attached::look(&p),
    };
    paths.into_iter().map(one).collect()
}

/// Whether the other computer has the note, or what to do.
pub(super) fn delivered(answer: Response) -> Result<(), Problem> {
    let (code, why) = match answer {
        Response::Scratchpad(Delivery::Received(_)) => return Ok(()),
        Response::Scratchpad(Delivery::Refused(why)) => {
            return Err((409, crate::plain::line(&why)));
        }
        Response::Refused { reason } => return Err((403, crate::plain::line(&reason))),
        Response::Scratchpad(Delivery::Disabled) => (
            403,
            "The other computer has turned off scratchpad delivery in Settings.",
        ),
        Response::Scratchpad(Delivery::Full) => (409, FULL_THERE),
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
