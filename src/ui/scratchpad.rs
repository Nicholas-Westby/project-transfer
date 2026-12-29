//! The editor keeps its draft when a new note arrives. Sending a copy
//! and saving the local note are independent actions.
use super::{App, Sheet, dialogs, focus, said, sheet_room, tour, widgets};
use crate::core::{Action, UiState};
use crate::model::InstanceId;
use crate::scratchpad::files::Attached;
use crate::scratchpad::links::Link;
use crate::scratchpad::{Change, Entry, Note, Version};
use egui::{Button, Ui};
use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;

mod clear;
mod files;
mod links;
mod parts;
mod refresh;
mod versions;

/// How tall the window has to be for what comes and goes to have lines of
/// its own: a note's links, and what is wrong with it. In a lower one it
/// goes on lines that are there anyway, so that the buttons stay in sight.
const LINED: f32 = 520.;

fn lined(ui: &Ui) -> bool {
    ui.ctx().content_rect().height() >= LINED
}

/// Whether the window has room for the sheet to say what it is for, which
/// takes more lines in a narrow one.
fn roomy(ui: &Ui) -> bool {
    let window = ui.ctx().content_rect();
    window.height() >= if window.width() < 500. { LINED } else { 440. }
}

/// The note a draft is of, as it was when the two were last in step. Not
/// what it held before: files of those versions would stay for it.
#[derive(Clone, Debug, PartialEq)]
struct Original {
    id: Uuid,
    now: Version,
}

impl Original {
    fn of(e: &Entry) -> Original {
        Original {
            id: e.id,
            now: e.now.clone(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    original: Option<Original>,
    note: Note,
    files: Vec<Attached>,
    /// The note that `fault`, `hides` and `links` are of. A long note is
    /// read through when it changes, not on every frame.
    /// Its first file's name goes with it, which names a note without one.
    judged: Option<(Note, Option<String>)>,
    fault: Option<String>,
    hides: bool,
    links: Arc<[Link]>,
    peer: Option<InstanceId>,
    waiting: Option<Uuid>,
    message: Option<Result<String, String>>,
    /// What others did to the note while it was edited here. It is told until
    /// the edits are saved or discarded.
    overtaken: Option<String>,
    /// When the note that shows took the place of another one, and that its
    /// fields have yet to start afresh with it.
    since: Option<Instant>,
    anew: bool,
    clearing: Option<Clear>,
    /// Two versions of the note, which show over the scratchpad.
    versions: Option<versions::Compare>,
    /// The version that was asked for again.
    bringing_back: Option<u32>,
    fields: Uuid,
    /// Where the keyboard goes in this frame, and in the next one.
    spot: Option<Spot>,
    next: Option<Spot>,
    /// Where it was when this computer was asked, to go back to.
    back: Option<Spot>,
}

#[derive(Clone, Debug, PartialEq)]
enum Clear {
    One,
    All(Arc<Vec<Entry>>),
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
    All,
    Keep,
    Send,
    Files,
    Versions,
}

impl App {
    pub(super) fn scratchpad_button(&mut self, ui: &mut Ui, s: &UiState) {
        let label = match s.scratchpad.len() {
            0 => "Scratchpad".to_owned(),
            n => format!("Scratchpad ({n})"),
        };
        if widgets::quiet(ui, &label, None).clicked() {
            self.open_scratchpad(s);
        }
    }

    pub(super) fn scratchpad_sheet(&mut self, ui: &Ui, s: &UiState, mut d: Draft) {
        d.refresh(s);
        if let Some(o) = &d.original {
            // One that is replaced while it is open is no news in the inbox.
            self.view.notes_seen.insert((o.id, o.now.number));
        }
        // A spot asked for holds for one frame: a control that isn't drawn
        // in it must not take the keyboard whenever it next shows.
        d.spot = d.next.take();
        let busy = d.waiting.is_some();
        let wide = dialogs::wide(ui);
        let r = dialogs::sheet(ui, "scratchpad", wide, !busy && !d.dirty(), |ui| {
            dialogs::sheet_title(ui, "Scratchpad");
            // Two lines, where that keeps the buttons in sight.
            let least = (parts::lines(ui, 2.), parts::lines(ui, 4.));
            sheet_room::filled(ui, "scratchpad", least, |ui, tall| {
                if roomy(ui) {
                    widgets::small_muted(
                        ui,
                        "Save notes here until you quit, or send a copy to a paired computer. Local programs with Control API access can read and edit saved notes.",
                    );
                    ui.add_space(6.);
                }
                // In parts by name: how much of this shows goes by the size
                // of the window, and what stays keeps the keyboard.
                let note = |ui: &mut Ui| {
                    let lined = lined(ui);
                    let gap = if lined { 4. } else { 0. };
                    d.choose(self, ui, s);
                    ui.add_space(gap);
                    ui.push_id(d.fields, |ui| d.fields(ui, s, tall));
                    ui.add_space(gap);
                    d.judge();
                    if lined {
                        links::show(ui, &d.links, d.settled(ui));
                        // Over the buttons, which stay where they are as it
                        // comes and goes: the text gives way to it.
                        if let Some(why) = d.trouble() {
                            widgets::error_text(ui, &why);
                        }
                    }
                    focus::keep(ui, "buttons", |ui| match d.clearing.clone() {
                        Some(which) => d.confirm_clear(self, ui, s, which),
                        None => d.actions(self, ui, s),
                    });
                };
                focus::keep(ui, "note", |ui| ui.add_enabled_ui(!busy, note));
            });
            ui.add_space(12.);
            let said = match &d.message {
                _ if busy => Some("Waiting for confirmation…"),
                Some(Ok(done)) => Some(done.as_str()),
                _ => None,
            };
            let status = |ui: &mut Ui| {
                tour::offer_beside(ui, tour::Topic::Scratchpad);
                if d.sending(self, ui, s) {
                    return;
                }
                if let Some(said) = said {
                    let r = widgets::muted(ui, said);
                    said::polite(ui, &r);
                }
            };
            dialogs::status_row(ui, status, |ui| {
                let close = if d.dirty() {
                    "Discard and close"
                } else {
                    "Close"
                };
                ui.add_enabled(!busy, Button::new(close)).clicked()
            })
        });
        self.versions_sheet(ui, s, &mut d);
        self.view.sheet = if r.dismissed || r.inner {
            Sheet::None
        } else {
            Sheet::Scratchpad(d)
        };
    }
}

impl Draft {
    /// The scratchpad as it opens: on the first note.
    pub(super) fn opened(s: &UiState) -> Draft {
        let mut draft = Draft {
            peer: s.selected_peer,
            ..Default::default()
        };
        draft.open(s.scratchpad.first());
        // A blank note is there to be written, not for the buttons over it.
        if s.scratchpad.is_empty() {
            draft.next = Some(Spot::Name);
        }
        draft
    }

    /// The scratchpad as it opens on the note `id`.
    pub(super) fn at(s: &UiState, id: Uuid) -> Draft {
        let mut draft = Draft::opened(s);
        if let Some(e) = s.scratchpad.iter().find(|e| e.id == id) {
            draft.open(Some(e));
        }
        draft
    }

    fn open(&mut self, entry: Option<&Entry>) {
        self.start_from(entry.map(Original::of));
    }

    fn start_from(&mut self, original: Option<Original>) {
        self.take_in(original);
        // A blank note must not inherit the undo history of a cleared one.
        self.fields = Uuid::new_v4();
    }

    /// Holds `original` from here on.
    fn take_in(&mut self, original: Option<Original>) {
        let now = original.as_ref().map(|o| &o.now);
        self.note = now.map(|v| v.note.clone()).unwrap_or_default();
        self.files = now.map(|v| v.files.clone()).unwrap_or_default();
        // The versions that show stay while it is the same note.
        let id = |o: &Option<Original>| o.as_ref().map(|o| o.id);
        if id(&original) != id(&self.original) {
            self.versions = None;
        }
        self.original = original;
        self.message = None;
        self.overtaken = None;
        self.clearing = None;
    }

    /// What keeps the note as it stands from being saved or sent, and the
    /// links in it.
    fn judge(&mut self) {
        let first = self.files.first().map(|a| a.name.as_str());
        let judged = self.judged.as_ref();
        if judged.is_some_and(|(note, had)| *note == self.note && had.as_deref() == first) {
            return;
        }
        let named = self.note.clone().named_for(&self.files);
        self.fault = named.checked_with(first.is_some()).err();
        self.hides = self.note.hides();
        self.links = crate::scratchpad::links::links(&self.note.text).into();
        self.judged = Some((self.note.clone(), first.map(String::from)));
    }

    fn dirty(&self) -> bool {
        match &self.original {
            Some(o) => self.note != o.now.note || self.files != o.now.files,
            None => {
                let n = &self.note;
                !n.name.is_empty() || !n.text.is_empty() || !self.files.is_empty()
            }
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
}
