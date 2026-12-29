//! Keeps the draft in step with the scratchpad: what became of what it
//! asked for, and a note that a program or another computer replaced or
//! cleared while it is open.
use super::{Clear, Draft, Original, Spot};
use crate::core::UiState;
use crate::scratchpad::{Author, Done, Entry, Version};
use crate::ui::widgets;
use egui::Ui;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A note that took the place of another under the pointer is copied, sent or
/// followed by no click for this long.
const SETTLE: Duration = Duration::from_secs(1);

impl Draft {
    pub(super) fn refresh(&mut self, s: &UiState) {
        let answered = self.answered(s);
        if self.waiting.is_some() {
            return;
        }
        self.follow(s, answered);
        // It names how many notes there were, and any other list of them is
        // refused once it is answered.
        if let Some(Clear::All(asked)) = &self.clearing
            && !Arc::ptr_eq(asked, &s.scratchpad)
        {
            self.clearing = None;
            self.message = Some(Err(crate::scratchpad::CHANGED.into()));
            self.next = Some(all(s));
        }
    }

    /// What went wrong with saving or sending the note, what keeps it from
    /// both, or what the edits would go over.
    pub(super) fn trouble(&self) -> Option<String> {
        let failed = self.message.as_ref().and_then(|m| m.as_ref().err());
        let failed = failed.filter(|_| self.waiting.is_none());
        let edits = self.dirty();
        let fault = self.fault.as_ref().filter(|_| edits && failed.is_none());
        let since = self.overtaken.as_ref();
        let since = since.filter(|_| edits && fault.is_none());
        let all = [failed, fault, since].into_iter().flatten();
        let all: Vec<&str> = all.map(String::as_str).collect();
        (!all.is_empty()).then(|| all.join(" "))
    }

    /// Whether the note has shown long enough for a click to be about it, and
    /// not about the one whose place it took under the pointer. What is copied,
    /// sent or opened by such a click nobody would have read.
    pub(super) fn settled(&self, ui: &Ui) -> bool {
        let left = self.since.and_then(|at| SETTLE.checked_sub(at.elapsed()));
        if let Some(left) = left {
            ui.ctx().request_repaint_after(left);
        }
        left.is_none()
    }

    /// Takes in the answer to what the draft asked for last. Returns whether
    /// there was one.
    fn answered(&mut self, s: &UiState) -> bool {
        let Some((id, result)) = &s.scratch_result else {
            return false;
        };
        if self.waiting != Some(*id) {
            return false;
        }
        self.waiting = None;
        self.clearing = None;
        let back = self.bringing_back.take();
        // Every control was off while this waited, and a control that
        // is off gives up the keyboard.
        self.next = match result {
            Ok(Done::Cleared) => Some(Spot::Name),
            Ok(Done::Saved(..)) if back.is_none() => Some(Spot::Copy),
            _ => self.back.take(),
        };
        self.message = Some(match result {
            Ok(Done::Cleared) => {
                self.open(None);
                let all = self.back == Some(Spot::All);
                Ok(if all {
                    "All notes cleared."
                } else {
                    "Note cleared."
                }
                .into())
            }
            Ok(Done::Saved(id, version)) => {
                // As it was saved: what came since is told of apart.
                let entry = s.scratchpad.iter().find(|e| e.id == *id);
                self.start_from(entry.map(|e| Original {
                    id: *id,
                    now: e.version(*version).unwrap_or(&e.now).clone(),
                }));
                Ok(match back {
                    Some(old) => format!("Version {old} is back, as version {version}."),
                    None => "Note saved.".into(),
                })
            }
            Ok(Done::Sent(_, 0)) => Ok("Copy delivered.".into()),
            Ok(Done::Sent(_, 1)) => Ok("Copy delivered, without 1 link in its folders.".into()),
            Ok(Done::Sent(_, n)) => {
                Ok(format!("Copy delivered, without {n} links in its folders."))
            }
            Ok(Done::Copied(n, to)) => {
                let files = widgets::plural(*n, "file", "files");
                Ok(format!("Saved {files} to {}.", widgets::display_path(to)))
            }
            Ok(Done::Stopped) => Ok("Stopped. The note was not sent.".into()),
            Err(why) => Err(why.clone()),
        });
        true
    }

    /// Takes in what a program or another computer did to the open note. An
    /// edit stays, and the note it is of. What the draft was `answered` just
    /// now is told with it.
    fn follow(&mut self, s: &UiState, answered: bool) {
        if !self.dirty() {
            self.overtaken = None;
        }
        let Some(old) = &self.original else {
            return;
        };
        let now = s.scratchpad.iter().find(|e| e.id == old.id);
        if now.is_some_and(|e| e.now == old.now) {
            return;
        }
        let what = now.map(|e| became(&old.now, e));
        if self.dirty() {
            self.original = now.map(Original::of);
            self.clearing = None;
            self.overtaken = Some(match what {
                Some(what) => format!(
                    "{what} while you were editing. Save note makes yours the newest, and \
                     Versions keeps both."
                ),
                None => "The saved note was cleared. Save this draft as a new note.".into(),
            });
            return;
        }
        let asked = self.clearing.take();
        // One that went back has nothing left to compare it with.
        let newer = now.is_some_and(|e| e.now.number > old.now.number);
        let compare = if newer {
            " Versions shows what changed."
        } else {
            ""
        };
        let told = self.message.take().filter(|m| answered || m.is_err());
        // In the same fields, or the keyboard and the lines in sight would go.
        self.take_in(now.map(Original::of));
        (self.anew, self.since) = (true, Some(Instant::now()));
        let what = what.map(|what| format!("{what}.{compare}"));
        self.message = match (told, what) {
            (Some(Ok(done)), Some(what)) => Some(Ok(format!("{done} {what}"))),
            (Some(Err(why)), Some(what)) => Some(Err(format!("{why} {what}"))),
            (told, what) => told.or(what.map(Ok)),
        };
        // The question was about what the sheet no longer shows, and
        // the keyboard was on its answers.
        if let Some(which) = asked {
            let (why, spot) = match (which, now) {
                (Clear::All(_), _) => (crate::scratchpad::CHANGED, all(s)),
                (Clear::One, Some(_)) => (crate::scratchpad::NOTE_CHANGED, Spot::Clear),
                (Clear::One, None) => ("The note is cleared already.", Spot::Name),
            };
            self.message = Some(Err(why.into()));
            self.next = Some(spot);
        }
    }
}

/// What happened to a note that held `old`.
fn became(old: &Version, e: &Entry) -> String {
    // The newer ones went with the computer that wrote them.
    if e.now.number < old.number {
        return format!("This note went back to version {}", e.now.number);
    }
    match &e.now.by {
        Author::Computer { name, .. } => format!("{name} replaced this note"),
        Author::Program => "A program replaced this note".into(),
        Author::User => "This note changed".into(),
    }
}

/// Where the keyboard goes from a question about all notes: to the button
/// that asks it, which only shows while there are several.
fn all(s: &UiState) -> Spot {
    match s.scratchpad.len() {
        0 | 1 => Spot::Name,
        _ => Spot::All,
    }
}
