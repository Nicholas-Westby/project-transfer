//! Only the authenticated local API and the window can edit or read
//! notes. Each change of one keeps what it held before.
use super::Core;
use crate::scratchpad::files::Attached;
use crate::scratchpad::{Author, CHANGED, Change, Done, Entry, MAX_NOTES, NOTE_CHANGED, Note};
use crate::transfer::projects::now_ms;
use std::sync::Arc;
use uuid::Uuid;

const FULL: &str = "The scratchpad is full. Clear a note first.";
pub(super) const MISSING: &str = "That note is gone. Refresh the scratchpad.";
pub(super) type Problem = (u16, String);

pub(super) fn problem(code: u16, why: &str) -> Problem {
    (code, why.to_owned())
}

/// What a note is to hold from here on.
pub(super) struct Write {
    /// The note to write anew. None adds one.
    pub to: Option<Uuid>,
    /// The version its writer read, if nothing newer may be there.
    pub read: Option<u32>,
    pub by: Author,
    pub note: Note,
    pub files: Vec<Attached>,
}

impl Core {
    pub(super) fn edit_scratchpad(&self, request: Uuid, change: Change) {
        let core = self.clone();
        tokio::spawn(async move {
            let result = core
                .change_note(change, request)
                .await
                .map_err(|(_, why)| why);
            core.ui
                .update(|s| s.scratch_result = Some((request, result)));
        });
    }

    async fn change_note(&self, change: Change, asked: Uuid) -> Result<Done, Problem> {
        match change {
            Change::Clear(id, number) => self.clear_note(id, Some(number)),
            Change::ClearAll(shown) => self.ui.update(|s| {
                // Every write goes through Arc::make_mut. Holding the list
                // from the question catches even an edit in the same ms.
                if !Arc::ptr_eq(&shown, &s.scratchpad) {
                    return Err(problem(409, CHANGED));
                }
                s.scratchpad = Arc::default();
                Ok(Done::Cleared)
            }),
            Change::Save(to, note, files) => self.save_note(Write {
                to,
                read: None,
                by: Author::User,
                note,
                files,
            }),
            Change::BringBack(id, number) => self.bring_back(id, number),
            Change::CopyFiles(files, to) => self.copy_note_files(files, to).await,
            Change::Send(to, note, files) => {
                let copy = super::scratchpad_send::Copy {
                    to,
                    note,
                    files,
                    replaces: None,
                };
                self.send_copy(copy, Some(asked)).await
            }
        }
    }

    /// `read` is the version it has to have still, if it matters.
    pub(super) fn clear_note(&self, id: Uuid, read: Option<u32>) -> Result<Done, Problem> {
        self.ui.update(|s| {
            let i = s.scratchpad.iter().position(|e| e.id == id);
            let i = i.ok_or_else(|| problem(404, MISSING))?;
            if read.is_some_and(|read| read != s.scratchpad[i].now.number) {
                return Err(problem(409, NOTE_CHANGED));
            }
            Arc::make_mut(&mut s.scratchpad).remove(i);
            Ok(Done::Cleared)
        })
    }

    /// Writes what someone at this computer wrote, once it is held to the
    /// rules of a note.
    pub(super) fn save_note(&self, w: Write) -> Result<Done, Problem> {
        let note = w.note.named_for(&w.files).checked_with(!w.files.is_empty());
        let note = note.map_err(|e| (400, e))?;
        let (id, version) = self.write_note(Write { note, ..w })?;
        Ok(Done::Saved(id, version))
    }

    /// Returns the note's id and the number of its newest version.
    pub(super) fn write_note(&self, w: Write) -> Result<(Uuid, u32), Problem> {
        self.ui.update(|s| {
            // Refused before the list is touched: one that nothing changed
            // stays the list that a question about clearing it holds.
            let Some(to) = w.to else {
                if s.scratchpad.len() >= MAX_NOTES {
                    return Err(problem(409, FULL));
                }
                let entry = Entry::new(w.by, w.note, w.files, now_ms());
                let id = entry.id;
                Arc::make_mut(&mut s.scratchpad).insert(0, entry);
                return Ok((id, 1));
            };
            // Another computer reaches the notes it sent, and is told of any
            // other what it is told of one that isn't there.
            let from = w.by.computer();
            let its = |e: &Entry| e.id == to && (from.is_none() || e.origin == from);
            let at = s.scratchpad.iter().position(its);
            let at = at.ok_or_else(|| problem(404, MISSING))?;
            let old = &s.scratchpad[at];
            if w.read.is_some_and(|read| read != old.now.number) {
                let newest = old.now.number;
                let why = format!(
                    "The note is at version {newest} now. Read it again before you replace it."
                );
                return Err((409, why));
            }
            // Saved as it is, it is no change, and still by who wrote it.
            if old.holds(&w.note, &w.files) {
                return Ok((to, old.now.number));
            }
            let entries = Arc::make_mut(&mut s.scratchpad);
            let mut entry = entries.remove(at);
            // Its user finds it where it was, and what came anew on top.
            let at = if w.by == Author::User { at } else { 0 };
            entry.write(w.by, w.note, w.files, now_ms());
            let version = entry.now.number;
            entries.insert(at, entry);
            Ok((to, version))
        })
    }

    fn bring_back(&self, id: Uuid, number: u32) -> Result<Done, Problem> {
        self.ui.update(|s| {
            let at = s.scratchpad.iter().position(|e| e.id == id);
            let at = at.ok_or_else(|| problem(404, MISSING))?;
            let entry = &mut Arc::make_mut(&mut s.scratchpad)[at];
            match entry.bring_back(number, now_ms()) {
                true => Ok(Done::Saved(id, entry.now.number)),
                false => Err(problem(404, "That version is gone. Choose another one.")),
            }
        })
    }
}
