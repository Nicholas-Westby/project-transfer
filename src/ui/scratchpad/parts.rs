//! What the scratchpad's sheet draws for a draft: the list of notes, the
//! two fields and what can be done with the note.
use super::{Clear, Draft, Spot, lined, links};
use crate::core::{PeerView, UiState};
use crate::scratchpad::{Change, MAX_BYTES, MAX_NAME_CHARS};
use crate::ui::tour::{self, Target};
use crate::ui::{App, command_fields::named, marks, menu, said, scroll, widgets};
use egui::{Button, Color32, RichText, ScrollArea, TextEdit, TextStyle, Ui, vec2};

/// Between the buttons for the note here and those that send a copy of it.
const APART: f32 = 16.;
/// What the mark of a button that opens a list takes.
const MARK: f32 = 20.;

/// How tall the field for a note's text is with `count` lines.
pub(super) fn lines(ui: &Ui, count: f32) -> f32 {
    (count * ui.text_style_height(&TextStyle::Body) + 4.).ceil()
}

/// How wide `text` is on one line.
fn text_width(ui: &Ui, text: &str, style: &TextStyle) -> f32 {
    let font = style.resolve(ui.style());
    let text = ui
        .painter()
        .layout_no_wrap(text.into(), font, Color32::PLACEHOLDER);
    text.size().x
}

/// How wide a button is that says `text`, with the gap after it.
fn button_width(ui: &Ui, text: &str) -> f32 {
    let pad = 2. * ui.spacing().button_padding.x + ui.spacing().item_spacing.x;
    text_width(ui, text, &TextStyle::Button) + pad
}

/// Whether the line of a wrapping row has room for `wide` more points. If
/// not, the next thing starts a new line, where egui would have cut it
/// short or broken it to fit this one.
fn room_for(ui: &mut Ui, wide: f32) -> bool {
    let fits = ui.available_rect_before_wrap().width() >= wide;
    if !fits {
        ui.end_row();
    }
    fits
}

impl Draft {
    pub(super) fn choose(&mut self, app: &App, ui: &mut Ui, s: &UiState) {
        ui.horizontal_wrapped(|ui| {
            let dirty = self.dirty();
            if !s.scratchpad.is_empty() {
                let label = format!("Open note ({})", s.scratchpad.len());
                let r = ui
                    .add_enabled_ui(!dirty, |ui| {
                        widgets::dropdown(ui, RichText::new(&label), true)
                    })
                    .inner;
                let tall = menu::room(ui, &r).y;
                menu::under(&r, "Open note").width(330.).show(|ui| {
                    menu::list(ui, tall, |ui| {
                        for e in s.scratchpad.iter() {
                            // Only a note that came from another computer
                            // starts with "From", whatever that computer or
                            // its note is called, and it leads the row: the
                            // other computer chose the rest.
                            let title = match &e.sender {
                                Some(from) => format!("From {from} · {}", e.note.name),
                                None => e.note.name.clone(),
                            };
                            let selected =
                                self.original.as_ref().is_some_and(|orig| orig.id == e.id);
                            if marks::choice(ui, selected, title).clicked() {
                                self.open(Some(e));
                                ui.close();
                            }
                        }
                    });
                });
            }
            if ui
                .add_enabled(!dirty && self.original.is_some(), Button::new("New note"))
                .clicked()
            {
                self.open(None);
                self.next = Some(Spot::Name);
            }
            if !dirty && s.scratchpad.len() > 1 {
                let all = ui.button("Clear all notes");
                self.land(Spot::All, &all);
                if all.clicked() {
                    self.question(Clear::All(s.scratchpad.clone()));
                }
            }
            if dirty && ui.button("Discard edits").clicked() {
                self.open(self.original.clone().as_ref());
                self.next = Some(Spot::Name);
            }
            self.files_row(app, ui);
            if lined(ui)
                && let Some(from) = self.sender()
            {
                let wide = text_width(ui, &from, &TextStyle::Body);
                room_for(ui, wide);
                widgets::muted(ui, from);
            }
        });
    }

    /// Who sent the note, if another computer did.
    fn sender(&self) -> Option<String> {
        let sender = self.original.as_ref()?.sender.as_ref()?;
        Some(format!("Received from {sender}"))
    }

    /// The note's name, and its text in a field `tall` points tall.
    pub(super) fn fields(&mut self, ui: &mut Ui, tall: f32) {
        let name = ui.horizontal(|ui| {
            widgets::muted(ui, "Note name");
            widgets::field(
                ui,
                TextEdit::singleline(&mut self.note.name)
                    .desired_width(f32::INFINITY)
                    .char_limit(MAX_NAME_CHARS),
            )
        });
        let name = name.inner;
        named(&name, "Note name", &self.note.name);
        self.land(Spot::Name, &name);
        match self.trouble().filter(|_| !lined(ui)) {
            None => {
                ui.horizontal(|ui| {
                    widgets::muted(ui, "Note text");
                    // The row over the note has no room for it there. An edit
                    // makes the note this computer's own.
                    if !lined(ui)
                        && !self.dirty()
                        && let Some(from) = self.sender()
                    {
                        widgets::muted(ui, from);
                    }
                });
            }
            // Beside what is there anyway: a line of its own would push a
            // button out of sight.
            Some(why) => {
                ui.horizontal_top(|ui| {
                    widgets::muted(ui, "Note text");
                    widgets::error_text(ui, why);
                });
            }
        }
        let area = ScrollArea::vertical()
            .id_salt("note")
            .max_height(tall)
            // A sheet has the height it had last frame: this gives the text
            // its own at once.
            .min_scrolled_height(tall)
            .auto_shrink([false, false]);
        let text = scroll::show(ui, area, |ui| {
            // No note holds more, and a paste of far more would be laid out
            // on every frame. A short one's field is as tall as the area, so
            // that a click anywhere there is one in the text.
            widgets::field(
                ui,
                TextEdit::multiline(&mut self.note.text)
                    .desired_width(f32::INFINITY)
                    .desired_rows(1)
                    .min_size(vec2(0., tall))
                    .char_limit(MAX_BYTES),
            )
        })
        .inner;
        named(&text, "Note text", &self.note.text);
        tour::mark(ui, Target::NoteText, &text);
        if name.changed() || text.changed() {
            self.message = None;
            self.clearing = None;
            // What is wrong with it may show over the text.
            ui.ctx().request_repaint();
        }
    }

    pub(super) fn actions(&mut self, app: &App, ui: &mut Ui, s: &UiState) {
        let fine = self.fault.is_none();
        let ready = s.peers.iter().filter(|p| !p.peer.must_pair_again());
        let ready: Vec<&PeerView> = ready.collect();
        ui.horizontal_wrapped(|ui| {
            let id = self.original.as_ref().map(|e| e.id);
            let save = ui.add_enabled(fine && self.dirty(), Button::new("Save note"));
            self.land(Spot::Save, &save);
            if save.clicked() {
                self.ask(
                    app,
                    Change::Save(id, self.note.clone(), self.files.clone()),
                    Spot::Save,
                );
            }
            let copy = ui.add_enabled(!self.note.text.is_empty(), Button::new("Copy text"));
            self.land(Spot::Copy, &copy);
            if copy.clicked() {
                ui.ctx().copy_text(self.note.text.clone());
                self.message = Some(Ok("Copied.".into()));
            }
            tour::mark_at(ui, Target::NoteSave, save.rect.union(copy.rect));
            // A draft that was never saved is dropped with Discard edits.
            let clear = ui.add_enabled(id.is_some(), Button::new("Clear note"));
            self.land(Spot::Clear, &clear);
            if clear.clicked() {
                self.question(Clear::One);
            }
            // After the others, which stay where they are as this one comes
            // and goes. Nobody finds by hand what doesn't show.
            let hidden = "Remove hidden characters";
            if self.hides && self.fault.is_some() && self.dirty() {
                let wide = button_width(ui, hidden);
                room_for(ui, wide);
                if ui.button(hidden).clicked() {
                    self.note = self.note.without_hidden();
                    self.judge();
                    self.next = Some(Spot::Save);
                }
            }
            // There is no room for both.
            else if !self.links.is_empty() && !lined(ui) {
                let wide = button_width(ui, &links::label(&self.links)) + MARK;
                room_for(ui, wide);
                links::list(ui, &self.links);
            } else {
                // What comes after them keeps its id, and so the keyboard.
                ui.skip_ahead_auto_ids(1);
            }
            if !ready.is_empty() {
                self.send(app, ui, &ready, fine);
            }
        });
        if ready.is_empty() {
            let why = match s.peers.is_empty() {
                true => "Pair a computer to send a copy.",
                false => {
                    "To send a copy, pair a computer again first. Open the menu in the bar above."
                }
            };
            widgets::small_muted(ui, why);
        }
    }

    /// Asks before `which` is cleared. What became of an earlier question
    /// says nothing of this one.
    fn question(&mut self, which: Clear) {
        self.clearing = Some(which);
        self.next = Some(Spot::Keep);
        self.message = None;
    }

    pub(super) fn confirm_clear(&mut self, app: &App, ui: &mut Ui, which: Clear) {
        let (question, keep, confirm, back, change) = match which {
            Clear::One => {
                let Some(entry) = &self.original else { return };
                (
                    "Clear this note on this computer? Copies already sent stay on the other computer.".into(),
                    "Keep note",
                    "Confirm clear",
                    Spot::Clear,
                    Change::Clear(entry.id),
                )
            }
            Clear::All(shown) => (
                format!(
                    "Clear all {} notes on this computer? Copies on other computers stay. You can't undo this.",
                    shown.len()
                ),
                "Keep notes",
                "Confirm clear all",
                Spot::All,
                Change::ClearAll(shown),
            ),
        };
        let asked = widgets::caution(ui, &question);
        said::polite(ui, &asked);
        ui.horizontal_wrapped(|ui| {
            let keep = ui.button(keep);
            self.land(Spot::Keep, &keep);
            if keep.clicked() {
                self.clearing = None;
                self.next = Some(back);
            }
            // It comes up where the buttons before it were: the second half
            // of a double-click on Clear note must not land on it.
            let clear = ui.button(confirm);
            if clear.clicked() && !clear.double_clicked() && !clear.triple_clicked() {
                self.ask(app, change, back);
            }
        });
    }

    /// Whom to send a copy to, and the button that does, on the row of the
    /// note's own buttons or, without the room there, on a line under them.
    fn send(&mut self, app: &App, ui: &mut Ui, ready: &[&PeerView], fine: bool) {
        let peer = ready.iter().find(|p| Some(p.peer.id) == self.peer);
        let label = peer.map_or("Choose a computer".to_owned(), |p| {
            format!("To {}", p.peer.name)
        });
        // The list cuts a name to the rest of its line, and would take what
        // Send copy needs of it.
        let both = button_width(ui, &label) + MARK + button_width(ui, "Send copy");
        if room_for(ui, APART + both) {
            ui.add_space(APART);
        }
        let list = widgets::dropdown(ui, RichText::new(&label), true);
        menu::under(&list, &label).show(|ui| {
            for p in ready {
                if marks::choice(ui, Some(p.peer.id) == self.peer, &p.peer.name).clicked() {
                    self.peer = Some(p.peer.id);
                    self.message = None;
                    ui.close();
                }
            }
        });
        let send = ui.add_enabled(fine && peer.is_some(), Button::new("Send copy"));
        self.land(Spot::Send, &send);
        tour::mark_at(ui, Target::NoteSend, list.rect.union(send.rect));
        if send.clicked()
            && let Some(to) = peer
        {
            let change = Change::Send(to.peer.id, self.note.clone(), self.files.clone());
            self.ask(app, change, Spot::Send);
        }
    }
}
