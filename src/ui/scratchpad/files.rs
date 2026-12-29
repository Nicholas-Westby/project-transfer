//! The files and folders of a note: one button that lists them, with what
//! adds and removes them, so that they take a line of the sheet however
//! many there are, and what saves the ones that another computer sent.
use super::{Draft, Spot, lined};
use crate::core::{Action, NoteSending, UiState};
use crate::plain::name as plain_name;
use crate::scratchpad::files::{Attached, Known};
use crate::scratchpad::{Change, Entry};
use crate::ui::theme::Palette;
use crate::ui::{App, links, menu, project_menu, rows, said, tips, widgets};
use crate::units;
use egui::{Button, Frame, Margin, RichText, Ui};
use std::path::PathBuf;

const WIDE: f32 = 360.;

/// What was chosen in the list, done once it is drawn.
enum Asked {
    AddFiles,
    AddFolder,
    Remove(usize),
    Save,
    Show,
}

impl Draft {
    /// The button that lists them.
    pub(super) fn files_row(&mut self, app: &App, ui: &mut Ui, s: &UiState) {
        self.take_dropped(ui, s);
        let label = match self.files.len() {
            // A low window has no second line for the row it is in.
            0 if !lined(ui) => "Files".to_owned(),
            0 => "Attach files".to_owned(),
            n => format!("Files ({n})"),
        };
        let r = widgets::dropdown(ui, RichText::new(&label), true);
        self.land(Spot::Files, &r);
        let tall = menu::room(ui, &r).y;
        let mut asked = None;
        menu::under(&r, &label).width(WIDE).show(|ui| {
            menu::list(ui, tall, |ui| asked = self.files_list(ui));
        });
        if let Some(asked) = asked {
            self.files_asked(app, s, asked);
        }
    }

    fn files_list(&self, ui: &mut Ui) -> Option<Asked> {
        let mut asked = None;
        // First what one does with files that came.
        if self.files.iter().any(|f| f.kept.is_some()) {
            if ui.button("Save all to a folder…").clicked() {
                asked = Some(Asked::Save);
            }
            // The saved note's, which the draft may have taken some off.
            if self.original.is_some() && ui.button(project_menu::reveal_words(None)).clicked() {
                asked = Some(Asked::Show);
            }
            ui.separator();
        }
        if ui.button("Add files…").clicked() {
            asked = Some(Asked::AddFiles);
        }
        if ui.button("Add a folder…").clicked() {
            asked = Some(Asked::AddFolder);
        }
        if !self.files.is_empty() {
            ui.separator();
        }
        for (i, f) in self.files.iter().enumerate() {
            // In line with the words of the items above.
            let x = ui.spacing().button_padding.x.round() as i8;
            let margin = Frame::new().inner_margin(Margin::symmetric(x, 0));
            let gone = margin.show(ui, |ui| {
                let row = rows::Ends::new(ui, ("note file", i)).wrap();
                row.show(
                    ui,
                    |ui| {
                        let r = ui.label(told(f));
                        tips::tip(r, f.path.display().to_string());
                    },
                    |ui| {
                        let r = links::quiet(ui, "Remove", Some(Palette::of(ui.ctx()).removed));
                        said::named(r, &format!("Remove {}", plain_name(&f.name))).clicked()
                    },
                )
                .1
            });
            if gone.inner {
                asked = Some(Asked::Remove(i));
            }
        }
        if asked.is_some() {
            ui.close();
        }
        asked
    }

    fn files_asked(&mut self, app: &App, s: &UiState, asked: Asked) {
        match asked {
            Asked::AddFiles => {
                let picked = app.picker.pick_files("Choose files for the note", true);
                self.attach(s, picked);
            }
            Asked::AddFolder => {
                let picked = app.picker.pick_folder("Choose a folder for the note");
                self.attach(s, picked.into_iter().collect());
            }
            Asked::Remove(i) => {
                self.files.remove(i);
                self.message = None;
            }
            Asked::Save => {
                let title = "Choose where to save the files";
                if let Some(to) = app.picker.pick_folder(title) {
                    self.ask(app, Change::CopyFiles(self.files.clone(), to), Spot::Files);
                }
            }
            Asked::Show => {
                if let Some(e) = &self.original {
                    app.act(Action::ShowNoteFiles(e.id));
                }
            }
        }
        self.next.get_or_insert(Spot::Files);
    }

    fn attach(&mut self, s: &UiState, paths: Vec<PathBuf>) {
        let known = Known::of(&[], s.scratchpad.iter().flat_map(Entry::files));
        for path in paths {
            if self.files.iter().any(|f| f.path == path) {
                continue;
            }
            match known.look(&path) {
                Ok(f) => {
                    self.files.push(f);
                    self.message = None;
                }
                Err(why) => self.message = Some(Err(why)),
            }
        }
    }

    /// Files dragged onto the window go to the note that is open in it.
    fn take_dropped(&mut self, ui: &Ui, s: &UiState) {
        let dropped = ui.input(|i| {
            let files = i.raw.dropped_files.iter();
            files.map(|f| f.path().to_owned()).collect::<Vec<_>>()
        });
        if !dropped.is_empty() {
            self.attach(s, dropped);
        }
    }

    /// Where the files are that this sheet sends, in place of what it says
    /// while it waits for an answer, and what stops them.
    pub(super) fn sending(&self, app: &App, ui: &mut Ui, s: &UiState) -> bool {
        let Some(NoteSending {
            request,
            done,
            total,
        }) = s.note_sending.filter(|n| Some(n.request) == self.waiting)
        else {
            return false;
        };
        let far = match total {
            0 => "Preparing the files…".to_owned(),
            _ => format!("Sent {} of {}", units::size(done), units::size(total)),
        };
        widgets::muted(ui, far);
        if ui.add(Button::new("Stop sending")).clicked() {
            app.act(Action::StopNote(request));
        }
        true
    }
}

/// A file with its size, a folder with what is in it where that is known.
fn told(f: &Attached) -> String {
    let name = plain_name(&f.name);
    match (f.folder, f.files, f.bytes) {
        (true, Some(n), Some(b)) => {
            let files = widgets::plural(n, "file", "files");
            format!("{name} · folder, {files}, {}", units::size(b))
        }
        (true, ..) => format!("{name} · folder"),
        (false, _, Some(b)) => format!("{name} · {}", units::size(b)),
        (false, ..) => name,
    }
}
