//! Scratchpad notes for programs on this computer: `/v1/scratchpad`.
use super::scratchpad::{MISSING, Problem, Write, problem};
use super::scratchpad_send::Copy;
use super::{Core, lock};
use crate::control::query::{BRIEF, Query};
use crate::control::{http::Reply, transfer_pick::computer};
use crate::scratchpad::files::{Attached, Known};
use crate::scratchpad::{Author, Done, Entry, Note, Version};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
enum Body {
    Save {
        id: Option<Uuid>,
        /// The version the program read, if nothing newer may be there.
        version: Option<u32>,
        name: String,
        text: Option<String>,
        files: Option<Vec<PathBuf>>,
    },
    Clear {
        id: Uuid,
    },
    Send {
        computer: String,
        /// The note there that this one goes in the place of.
        replaces: Option<Uuid>,
        #[serde(default)]
        name: String,
        #[serde(default)]
        text: String,
        #[serde(default)]
        files: Vec<PathBuf>,
    },
}

impl Core {
    /// Every note here, and those that programs here sent elsewhere, which
    /// they can replace there.
    pub(super) fn notes_reply(&self) -> Reply {
        let sent = lock(&self.notes_sent).clone();
        let (notes, sent) = {
            let s = self.ui.lock();
            let told = sent.iter().map(|n| {
                json!({
                    "id": n.id,
                    "computer": s.peer(n.to).map(|p| &p.peer.name),
                    "computer_id": n.to,
                    "name": n.name,
                    "at_ms": n.at_ms,
                })
            });
            (s.scratchpad.clone(), told.collect::<Vec<_>>())
        };
        let notes: Vec<Value> = notes.iter().map(entry).collect();
        Reply::json(200, &json!({ "notes": notes, "sent": sent }))
    }

    /// The note `id` with what it held before, the oldest first.
    pub(super) fn one_note_reply(&self, id: &str, query: &str) -> Reply {
        let query = match Query::read(query, &[BRIEF]) {
            Ok(query) => query,
            Err(reply) => return reply,
        };
        let all = self.ui.lock().scratchpad.clone();
        let id = id.parse::<Uuid>().ok();
        let Some(e) = all.iter().find(|e| Some(e.id) == id) else {
            return Reply::error(
                404,
                "There is no note with that id. See GET /v1/scratchpad.",
            );
        };
        let mut told = entry(e);
        // They can hold many times what the note itself does.
        if !query.brief() {
            told["earlier"] = e.earlier.iter().map(|v| version(v)).collect();
        }
        Reply::json(200, &told)
    }

    pub(super) async fn note_reply(&self, bytes: &[u8]) -> Reply {
        let Ok(body) = serde_json::from_slice::<Body>(bytes) else {
            return Reply::error(
                400,
                "Use save, send or clear with the fields in GET /v1/help?topic=scratchpad.",
            );
        };
        match self.note_done(body).await {
            Ok(said) => Reply::json(200, &said),
            Err(Refusal::Note((code, why))) => Reply::error(code, why),
            Err(Refusal::Computer(reply)) => reply,
        }
    }

    async fn note_done(&self, body: Body) -> Result<Value, Refusal> {
        let bad = |why: String| Refusal::Note((400, why));
        let done = match body {
            Body::Save {
                id,
                version,
                name,
                text,
                files,
            } => {
                if id.is_none() && version.is_some() {
                    return Err(bad("Give the note's id with its version.".into()));
                }
                // Before what it would keep of that note is missed in it.
                if id.is_some() && !self.has_note(id) {
                    return Err(problem(404, MISSING).into());
                }
                // Those the note has already stay unless a list is given.
                let old = self.note_files(id);
                let files = files.map(|all| self.looked(all, &old)).transpose();
                let files = files.map_err(bad)?.unwrap_or(old);
                // Left out, it stays, or a new name would cost the text.
                let text = text.unwrap_or_else(|| self.note_text(id));
                self.save_note(Write {
                    to: id,
                    read: version,
                    by: Author::Program,
                    note: Note { name, text },
                    files,
                })?
            }
            Body::Clear { id } => {
                let going = self.going(id);
                let done = self.clear_note(id, None)?;
                super::scratchpad_files::gone(going).await;
                done
            }
            Body::Send {
                computer: who,
                replaces,
                name,
                text,
                files,
            } => {
                let files = self.looked(files, &[]).map_err(bad)?;
                let to = {
                    let peers = self.shared.peers.read().await;
                    computer(&peers, Some(&who)).map_err(Refusal::Computer)?.id
                };
                let copy = Copy {
                    to,
                    note: Note { name, text },
                    files,
                    replaces,
                };
                self.send_copy(copy, None).await?
            }
        };
        Ok(match done {
            Done::Saved(id, version) => json!({"id": id, "saved": true, "version": version}),
            Done::Cleared => json!({"cleared": true}),
            Done::Sent(id, 0) => json!({"id": id, "delivered": true}),
            Done::Sent(id, links) => {
                json!({"id": id, "delivered": true, "links_left_out": links})
            }
            Done::Copied(..) | Done::Stopped => json!({}),
        })
    }

    fn has_note(&self, id: Option<Uuid>) -> bool {
        let s = self.ui.lock();
        s.scratchpad.iter().any(|e| Some(e.id) == id)
    }

    /// The text of the note `id` here, if there is one.
    fn note_text(&self, id: Option<Uuid>) -> String {
        let s = self.ui.lock();
        let note = s.scratchpad.iter().find(|e| Some(e.id) == id);
        note.map(|e| e.now.note.text.clone()).unwrap_or_default()
    }

    /// The files of the note `id` here.
    fn note_files(&self, id: Option<Uuid>) -> Vec<Attached> {
        let s = self.ui.lock();
        let note = s.scratchpad.iter().find(|e| Some(e.id) == id);
        note.map(|e| e.now.files.clone()).unwrap_or_default()
    }

    /// The files at `paths` for a note that has `old`.
    fn looked(&self, paths: Vec<PathBuf>, old: &[Attached]) -> Result<Vec<Attached>, String> {
        let all = self.ui.lock().scratchpad.clone();
        let known = Known::of(old, all.iter().flat_map(Entry::files));
        paths.iter().map(|p| known.look(p)).collect()
    }
}

/// Why a program's request wasn't done.
enum Refusal {
    Note(Problem),
    /// It names no computer that this one is paired with, or several.
    Computer(Reply),
}

impl From<Problem> for Refusal {
    fn from(p: Problem) -> Refusal {
        // There is no list for a program to refresh.
        match p.1 == MISSING {
            true => Refusal::Note((p.0, "That note is gone. See GET /v1/scratchpad.".into())),
            false => Refusal::Note(p),
        }
    }
}

/// A note as programs read it: its newest version.
fn entry(e: &Entry) -> Value {
    let mut told = version(&e.now);
    told["id"] = json!(e.id);
    told
}

fn version(v: &Version) -> Value {
    let by = match v.by {
        Author::User => "user",
        Author::Program => "program",
        Author::Computer { .. } => "computer",
    };
    let mut told = json!({
        "version": v.number,
        "by": by,
        "from": v.by.computer(),
        "sender": v.by.sender(),
        "at_ms": v.at_ms,
        "name": v.note.name,
        "text": v.note.text,
        "files": v.files,
    });
    if v.files_gone {
        told["files_gone"] = json!(true);
    }
    if let Some(number) = v.again {
        told["restores"] = json!(number);
    }
    told
}
