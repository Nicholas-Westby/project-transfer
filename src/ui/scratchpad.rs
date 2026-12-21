//! The editor keeps its draft when a new note arrives. Sending a copy
//! and saving the local note are independent actions.
use super::{App, Sheet, dialogs, said, widgets};
use crate::core::{Action, UiState};
use crate::model::InstanceId;
use crate::scratchpad::{Change, Done, Entry, Note};
use egui::{Button, Ui};
use uuid::Uuid;

mod parts;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    original: Option<Entry>,
    note: Note,
    /// The note that `fault` and `hides` are of. A long note is read
    /// through when it changes, not on every frame.
    judged: Option<Note>,
    fault: Option<String>,
    hides: bool,
    peer: Option<InstanceId>,
    waiting: Option<Uuid>,
    message: Option<Result<String, String>>,
    clearing: bool,
    fields: Uuid,
    /// Where the keyboard goes in this frame, and in the next one.
    spot: Option<Spot>,
    next: Option<Spot>,
    /// Where it was when this computer was asked, to go back to.
    back: Option<Spot>,
}

/// A control the keyboard moves to once the one it was on has gone or can
/// no longer be worked: a button that gave way to its confirmation, or one
/// that has done its work. Left alone, the next Tab would start over at
/// the top of the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    Name,
    Save,
    Copy,
    Clear,
    Keep,
    Send,
}

impl App {
    pub(super) fn scratchpad_button(&mut self, ui: &mut Ui, s: &UiState) {
        let label = match s.scratchpad.len() {
            0 => "Scratchpad".to_owned(),
            n => format!("Scratchpad ({n})"),
        };
        if widgets::quiet(ui, &label, None).clicked() {
            let mut draft = Draft {
                peer: s.selected_peer,
                ..Default::default()
            };
            draft.open(s.scratchpad.first());
            self.view.sheet = Sheet::Scratchpad(draft);
        }
    }

    pub(super) fn scratchpad_sheet(&mut self, ui: &Ui, s: &UiState, mut d: Draft) {
        d.refresh(s);
        // A spot asked for holds for one frame: a control that isn't drawn
        // in it must not take the keyboard whenever it next shows.
        d.spot = d.next.take();
        let busy = d.waiting.is_some();
        let r = dialogs::sheet(ui, "scratchpad", 600., !busy && !d.dirty(), |ui| {
            dialogs::sheet_title(ui, "Scratchpad");
            dialogs::sheet_body(ui, |ui| {
                widgets::small_muted(
                    ui,
                    "Save notes here until you quit, or send a copy to a paired computer. Local programs with Control API access can read and edit saved notes.",
                );
                ui.add_space(8.);
                ui.add_enabled_ui(!busy, |ui| {
                    d.choose(ui, s);
                    ui.add_space(6.);
                    if let Some(sender) = d.original.as_ref().and_then(|e| e.sender.as_ref()) {
                        widgets::muted(ui, format!("Received from {sender}"));
                    }
                    ui.push_id(d.fields, |ui| d.fields(ui));
                    ui.add_space(6.);
                    match d.clearing {
                        true => d.confirm_clear(self, ui),
                        false => d.actions(self, ui, s),
                    }
                });
                ui.add_space(6.);
                if busy {
                    widgets::muted(ui, "Waiting for confirmation…");
                } else if let Some(message) = &d.message {
                    match message {
                        Ok(text) => {
                            let r = widgets::muted(ui, text);
                            said::polite(ui, &r);
                        }
                        Err(why) => {
                            widgets::error_text(ui, why);
                        }
                    }
                }
            });
            ui.add_space(10.);
            dialogs::right_row(ui, |ui| {
                let close = if d.dirty() {
                    "Discard and close"
                } else {
                    "Close"
                };
                ui.add_enabled(!busy, Button::new(close)).clicked()
            })
            .inner
        });
        self.view.sheet = if r.dismissed || r.inner {
            Sheet::None
        } else {
            Sheet::Scratchpad(d)
        };
    }
}

impl Draft {
    fn open(&mut self, entry: Option<&Entry>) {
        self.original = entry.cloned();
        self.note = entry.map(|e| e.note.clone()).unwrap_or_default();
        self.message = None;
        self.clearing = false;
        // A blank note must not inherit the undo history of a cleared one.
        self.fields = Uuid::new_v4();
    }

    /// What keeps the note as it stands from being saved or sent.
    fn judge(&mut self) {
        if self.judged.as_ref() == Some(&self.note) {
            return;
        }
        self.fault = self.note.clone().checked().err();
        self.hides = self.note.hides();
        self.judged = Some(self.note.clone());
    }

    fn dirty(&self) -> bool {
        match &self.original {
            Some(e) => self.note != e.note,
            None => !self.note.name.is_empty() || !self.note.text.is_empty(),
        }
    }

    /// Asks for `change`, with the keyboard to return to `back` unless
    /// the answer moves it on.
    fn ask(&mut self, app: &App, change: Change, back: Spot) {
        let id = Uuid::new_v4();
        self.waiting = Some(id);
        self.back = Some(back);
        app.act(Action::Scratchpad(id, change));
    }

    /// Gives `r` the keyboard if it is to go to `spot` in this frame.
    fn land(&mut self, spot: Spot, r: &egui::Response) {
        if self.spot == Some(spot) {
            r.request_focus();
            self.spot = None;
        }
    }

    fn refresh(&mut self, s: &UiState) {
        let find = |id| s.scratchpad.iter().find(|e| e.id == id);
        if let Some((id, result)) = &s.scratch_result
            && self.waiting == Some(*id)
        {
            self.waiting = None;
            self.clearing = false;
            // Every control was off while this waited, and a control that
            // is off gives up the keyboard.
            self.next = match result {
                Ok(Done::Cleared) => Some(Spot::Name),
                Ok(Done::Saved(_)) => Some(Spot::Copy),
                Ok(Done::Sent) | Err(_) => self.back.take(),
            };
            self.message = Some(match result {
                Ok(Done::Cleared) => {
                    self.open(None);
                    Ok("Note cleared.".into())
                }
                Ok(Done::Saved(id)) => {
                    self.open(find(*id));
                    Ok("Note saved.".into())
                }
                Ok(Done::Sent) => Ok("Copy delivered.".into()),
                Err(why) => Err(why.clone()),
            });
        }
        if let Some(old) = &self.original
            && self.waiting.is_none()
            && find(old.id) != Some(old)
        {
            if self.dirty() {
                self.original = None;
                self.clearing = false;
                self.message = Some(Err(
                    "The saved note changed. Save this draft as a new note.".into(),
                ));
            } else {
                self.open(find(old.id));
            }
        }
    }
}
