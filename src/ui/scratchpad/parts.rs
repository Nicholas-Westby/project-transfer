//! What the scratchpad's sheet draws for a draft: the list of notes, the
//! two fields and what can be done with the note.
use super::{Draft, Spot};
use crate::core::UiState;
use crate::scratchpad::{Change, MAX_BYTES, MAX_NAME_CHARS};
use crate::ui::{App, command_fields::named, marks, menu, said, scroll, widgets};
use egui::{Button, RichText, ScrollArea, TextEdit, Ui};

impl Draft {
    pub(super) fn choose(&mut self, ui: &mut Ui, s: &UiState) {
        ui.horizontal_wrapped(|ui| {
            let dirty = self.dirty();
            if !s.scratchpad.is_empty() {
                let label = format!("Open note ({})", s.scratchpad.len());
                let r = ui
                    .add_enabled_ui(!dirty, |ui| {
                        widgets::dropdown(ui, RichText::new(&label), true)
                    })
                    .inner;
                menu::under(&r, "Open note").width(330.).show(|ui| {
                    scroll::show(ui, ScrollArea::vertical().max_height(220.), |ui| {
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
            if dirty && ui.button("Discard edits").clicked() {
                self.open(self.original.clone().as_ref());
                self.next = Some(Spot::Name);
            }
        });
    }

    pub(super) fn fields(&mut self, ui: &mut Ui) {
        widgets::muted(ui, "Note name");
        let name = widgets::field(
            ui,
            TextEdit::singleline(&mut self.note.name)
                .desired_width(f32::INFINITY)
                .char_limit(MAX_NAME_CHARS),
        );
        named(&name, "Note name", &self.note.name);
        self.land(Spot::Name, &name);
        ui.add_space(6.);
        widgets::muted(ui, "Note text");
        let text = scroll::show(
            ui,
            ScrollArea::vertical().max_height(200.).id_salt("note"),
            |ui| {
                // No note holds more, and a paste of far more would be laid
                // out on every frame.
                widgets::field(
                    ui,
                    TextEdit::multiline(&mut self.note.text)
                        .desired_width(f32::INFINITY)
                        .desired_rows(6)
                        .char_limit(MAX_BYTES),
                )
            },
        )
        .inner;
        named(&text, "Note text", &self.note.text);
        if name.changed() || text.changed() {
            self.message = None;
            self.clearing = false;
        }
    }

    pub(super) fn actions(&mut self, app: &App, ui: &mut Ui, s: &UiState) {
        self.judge();
        if let Some(why) = &self.fault
            && self.dirty()
        {
            widgets::error_text(ui, why);
            // Nobody finds by hand what doesn't show.
            if self.hides && ui.button("Remove hidden characters").clicked() {
                self.note = self.note.without_hidden();
                self.judge();
            }
        }
        let fine = self.fault.is_none();
        ui.horizontal_wrapped(|ui| {
            let id = self.original.as_ref().map(|e| e.id);
            let save = ui.add_enabled(fine && self.dirty(), Button::new("Save note"));
            self.land(Spot::Save, &save);
            if save.clicked() {
                self.ask(app, Change::Save(id, self.note.clone()), Spot::Save);
            }
            let copy = ui.add_enabled(!self.note.text.is_empty(), Button::new("Copy text"));
            self.land(Spot::Copy, &copy);
            if copy.clicked() {
                ui.ctx().copy_text(self.note.text.clone());
                self.message = Some(Ok("Copied.".into()));
            }
            // A draft that was never saved is dropped with Discard edits.
            let clear = ui.add_enabled(id.is_some(), Button::new("Clear note"));
            self.land(Spot::Clear, &clear);
            if clear.clicked() {
                self.clearing = true;
                self.next = Some(Spot::Keep);
            }
        });
        ui.add_space(8.);
        self.send(app, ui, s, fine);
    }

    /// What stands in for the row of buttons once Clear note is pressed.
    pub(super) fn confirm_clear(&mut self, app: &App, ui: &mut Ui) {
        let asked = widgets::caution(
            ui,
            "Clear this note on this computer? Copies already sent stay on the other computer.",
        );
        said::polite(ui, &asked);
        ui.horizontal_wrapped(|ui| {
            let keep = ui.button("Keep note");
            self.land(Spot::Keep, &keep);
            if keep.clicked() {
                self.clearing = false;
                self.next = Some(Spot::Clear);
            }
            if ui.button("Confirm clear").clicked()
                && let Some(entry) = &self.original
            {
                self.ask(app, Change::Clear(entry.id), Spot::Clear);
            }
        });
    }

    fn send(&mut self, app: &App, ui: &mut Ui, s: &UiState, fine: bool) {
        let ready = || s.peers.iter().filter(|p| !p.peer.must_pair_again());
        if ready().next().is_none() {
            widgets::small_muted(
                ui,
                match s.peers.is_empty() {
                    true => "Pair a computer to send a copy.",
                    false => {
                        "To send a copy, pair a computer again first. Open the menu in the bar \
                         above."
                    }
                },
            );
            return;
        }
        ui.horizontal_wrapped(|ui| {
            let peer = ready().find(|p| Some(p.peer.id) == self.peer);
            let label = peer.map_or("Choose a computer".to_owned(), |p| {
                format!("To {}", p.peer.name)
            });
            let button = widgets::dropdown(ui, RichText::new(&label), true);
            menu::under(&button, &label).show(|ui| {
                for p in ready() {
                    if marks::choice(ui, Some(p.peer.id) == self.peer, &p.peer.name).clicked() {
                        self.peer = Some(p.peer.id);
                        self.message = None;
                        ui.close();
                    }
                }
            });
            let send = ui.add_enabled(fine && peer.is_some(), Button::new("Send copy"));
            self.land(Spot::Send, &send);
            if send.clicked()
                && let Some(to) = peer
            {
                self.ask(app, Change::Send(to.peer.id, self.note.clone()), Spot::Send);
            }
        });
    }
}
