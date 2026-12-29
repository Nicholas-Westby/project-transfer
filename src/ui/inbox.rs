//! The inbox: what came from other computers and waits to be seen. What
//! asks for an answer still opens by itself; a proposal put off for later
//! waits here, with notes, messages and pushes that arrived.

use super::theme::Palette;
use super::widgets::{ago, plural};
use super::{App, Sheet, dialogs, focus, links, notifications, said, settings, widgets};
use crate::core::{Action, Arrival, UiState};
use crate::scratchpad::Entry;
use crate::transfer::projects::now_ms;
use egui::{Label, Response, Ui};

/// Pushes from other computers. A pull was asked for here, so it is no news.
pub(super) fn arrivals(s: &UiState) -> impl Iterator<Item = &Arrival> {
    s.arrivals.iter().filter(|a| !a.asked)
}

/// " with 1 file", as a note's line ends.
fn with_files(e: &Entry) -> String {
    let all = &e.now.files;
    let folders = all.iter().filter(|f| f.folder).count() as u64;
    let files = plural(all.len() as u64 - folders, "file", "files");
    let dirs = plural(folders, "folder", "folders");
    match (all.len() as u64 - folders, folders) {
        (0, 0) => String::new(),
        (_, 0) => format!(" with {files}"),
        (0, _) => format!(" with {dirs}"),
        _ => format!(" with {files} and {dirs}"),
    }
}

impl App {
    pub(super) fn new_notes<'a>(&self, s: &'a UiState) -> Vec<&'a Entry> {
        let seen = &self.view.notes_seen;
        let new =
            |e: &&Entry| e.now.by.computer().is_some() && !seen.contains(&(e.id, e.now.number));
        s.scratchpad.iter().filter(new).collect()
    }

    pub(super) fn put_off_count(&self, s: &UiState) -> usize {
        let later = &self.view.proposals.later;
        s.proposals.iter().filter(|p| later.contains(&p.id)).count()
    }

    pub(super) fn inbox_sheet(&mut self, ui: &Ui, s: &UiState) {
        let r = dialogs::sheet(ui, "inbox", 560.0, true, |ui| {
            // Unasked: Enter pressed twice on the button that opens this
            // must not dismiss a message unread.
            let title = dialogs::sheet_title_unasked(ui, "Inbox");
            let parts = |ui: &mut Ui| {
                dialogs::sheet_body(ui, |ui| self.inbox_body(ui, s));
                ui.add_space(12.0);
                let buttons = |ui: &mut Ui| {
                    if s.notifications.len() > 1 && ui.button("Dismiss all").clicked() {
                        let all = s.notifications.iter().map(|n| n.id).collect();
                        self.act(Action::DismissNotifications(all));
                    }
                    widgets::primary(ui, "Close").clicked()
                };
                dialogs::right_row(ui, buttons).inner
            };
            let (close, lost) = focus::watch(ui, "inbox parts", parts);
            // It was on a button that went with what it dismissed.
            if lost {
                title.request_focus();
            }
            close
        });
        // A row may have opened something else.
        if (r.dismissed || r.inner) && self.view.sheet == Sheet::Inbox {
            self.view.sheet = Sheet::None;
        }
    }

    fn inbox_body(&mut self, ui: &mut Ui, s: &UiState) {
        // Some looks draw a box round the first heading, which the top would cut.
        ui.add_space(4.0);
        let (put_off, notes) = (self.put_off_count(s), self.new_notes(s));
        let came: Vec<&Arrival> = arrivals(s).collect();
        if put_off + notes.len() + came.len() + s.notifications.len() == 0 {
            widgets::muted(ui, "Nothing waits for you.");
            widgets::small_muted(
                ui,
                "Messages, notes, proposed commands and pushes from other computers come here.",
            );
            return;
        }
        if put_off > 0 {
            widgets::section(ui, "Waiting for your answer");
            let text = match put_off {
                1 => "Review proposed commands".to_string(),
                n => format!("Review proposed commands ({n} proposals)"),
            };
            if ui.button(text).clicked() {
                self.view.proposals.later.clear();
                self.view.sheet = Sheet::None;
            }
            ui.add_space(10.0);
        }
        if !s.notifications.is_empty() {
            widgets::section(ui, "Messages");
            widgets::small_muted(ui, "The latest 50 stay until you dismiss them or quit.");
            ui.add_space(4.0);
            focus::keep(ui, "messages", |ui| self.notification_list(ui, s));
            ui.add_space(10.0);
        }
        if !notes.is_empty() {
            widgets::section(ui, "Notes");
            for e in notes {
                focus::keep(ui, e.id, |ui| self.new_note(ui, s, e));
            }
            ui.add_space(4.0);
        }
        if !came.is_empty() {
            widgets::section(ui, "Pushed here");
            let mut one = |a: &&Arrival| focus::keep(ui, a.id, |ui| self.arrival(ui, s, a));
            let buttons: Vec<Response> = came.iter().map(&mut one).collect();
            if let Some(at) = notifications::dismissed(&buttons) {
                self.act(Action::DismissArrivals(vec![came[at].id]));
            }
        }
    }

    fn new_note(&mut self, ui: &mut Ui, s: &UiState, e: &Entry) {
        let from = e.now.by.sender().unwrap_or("Another computer");
        let name = &e.now.note.name;
        let did = if e.now.number > 1 { "replaced" } else { "sent" };
        let text = format!("{from} {did} “{name}”{}", with_files(e));
        ui.add(Label::new(text).wrap());
        ui.horizontal_wrapped(|ui| {
            widgets::small_muted(ui, ago(now_ms(), e.now.at_ms));
            links::room(ui);
            let route = Palette::of(ui.ctx()).route;
            let open = widgets::quiet(ui, "Open note", Some(route));
            if said::named(open, &format!("Open note {name}")).clicked() {
                self.open_note(s, e.id);
            }
        });
        ui.add_space(6.0);
    }

    /// Returns the button that dismisses it.
    fn arrival(&mut self, ui: &mut Ui, s: &UiState, a: &Arrival) -> Response {
        let pal = Palette::of(ui.ctx());
        let files = plural(a.files, "file", "files");
        let gone = plural(a.removed, "file or folder", "files and folders");
        let (from, to) = (&a.from, &a.project_name);
        let text = match (a.files, a.removed) {
            (_, 0) => format!("{from} pushed {files} to {to} on this computer"),
            (0, _) => format!("{from} removed {gone} from {to} on this computer"),
            _ => format!("{from} pushed {files} to {to} on this computer and removed {gone}"),
        };
        ui.add(Label::new(text).wrap());
        if a.failed > 0 {
            let failed = plural(a.failed, "file", "files");
            widgets::error_text(ui, &format!("{failed} could not be written here."));
        }
        let row = ui.horizontal_wrapped(|ui| {
            widgets::small_muted(ui, ago(now_ms(), a.at_ms));
            links::room(ui);
            if s.project(a.project).is_some() {
                let open = widgets::quiet(ui, "Open project", Some(pal.route));
                if said::named(open, &format!("Open project {}", a.project_name)).clicked() {
                    self.view.sheet = Sheet::None;
                    self.show_project(Some(a.project));
                }
                links::room(ui);
            }
            if a.kept > 0 {
                let back = widgets::quiet(ui, "Restore replaced files…", Some(pal.route));
                let name = format!("Restore replaced files… {}", a.project_name);
                if said::named(back, &name).clicked() {
                    let mut draft = settings::Draft::from(&s.me);
                    draft.recovery.open = true;
                    self.view.sheet = Sheet::Settings(draft);
                    self.act(Action::ShowRecovery);
                }
                links::room(ui);
            }
            let gone = widgets::quiet(ui, "Dismiss", None);
            said::named(gone, &format!("Dismiss push to {}", a.project_name))
        });
        ui.add_space(6.0);
        row.inner
    }
}
