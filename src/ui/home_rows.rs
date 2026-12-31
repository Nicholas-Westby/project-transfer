//! The ways to Home, Find and Inbox that stand over the project list: a row
//! for each, or all on one line in a low window.

use super::changes_words::Mark;
use super::inbox::arrivals;
use super::list_width::INDENT;
use super::project_rows::project_row;
use super::theme::Palette;
use super::tips::Tips as _;
use super::{App, Sheet, links, said, widgets};
use crate::core::UiState;
use crate::notifications::Kind;
use egui::{Id, Ui, UiBuilder};

impl App {
    /// The ways to Home, the search and the inbox, over the projects.
    pub(super) fn home_row(&mut self, ui: &mut Ui, s: &UiState) {
        // One step of the ids, however many rows it has: see `LOW`.
        let rows = ui.scope(|ui| self.home_rows(ui, s));
        super::tour::mark(ui, super::tour::Target::Home, &rows.response);
    }

    /// The same on one line, for a low window: a row for each would leave
    /// no project in sight.
    pub(super) fn home_line(&mut self, ui: &mut Ui, s: &UiState) {
        let line = ui.scope(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(INDENT);
                let route = Some(Palette::of(ui.ctx()).route);
                // Known as the rows are, which keeps the keyboard on them
                // as the window's height changes.
                let one = |ui: &mut Ui, id: Id, text: &str| {
                    let known = UiBuilder::new().scope_id(id);
                    // One scope further in, as the fill of a row has its own.
                    let inner = |ui: &mut Ui| ui.scope(|ui| widgets::quiet(ui, text, route)).inner;
                    ui.scope_builder(known, inner).inner
                };
                let home = one(ui, Id::unique("home row"), "Home");
                self.focus_home(&home);
                if home.clicked() {
                    self.go_home();
                }
                links::room(ui);
                if one(ui, Id::unique(("Find", "row")), "Find").clicked() {
                    self.view.sheet = Sheet::Find(Default::default());
                }
                links::room(ui);
                let mark = self.inbox_mark(ui, s);
                let (text, said) = match &mark {
                    Some(m) => (format!("Inbox {}", m.text), format!("Inbox. {}", m.said)),
                    None => ("Inbox".to_string(), "Inbox".to_string()),
                };
                let inbox = one(ui, Id::unique(("Inbox", "row")), &text);
                if said::named(inbox, &said).clicked() {
                    self.view.sheet = Sheet::Inbox;
                }
            });
            ui.add_space(4.0);
        });
        super::tour::mark(ui, super::tour::Target::Home, &line.response);
    }

    /// Gives the keyboard to `r`, the way to Home, if that is where it goes.
    fn focus_home(&mut self, r: &egui::Response) {
        if std::mem::take(&mut self.view.home_focus) {
            r.request_focus();
        }
    }

    fn go_home(&mut self) {
        self.view.selected = None;
        self.view.selection = None;
        self.view.rename_project = None;
    }

    fn home_rows(&mut self, ui: &mut Ui, s: &UiState) {
        let shown = self.view.selected.is_none() && self.view.selection.is_none();
        let known = UiBuilder::new().scope_id(Id::unique("home row"));
        let r = ui.scope_builder(known, |ui| project_row(ui, "Home", shown, None));
        self.focus_home(&r.inner);
        let tip = "How every project here stands with the other computer.";
        if r.inner.tip(tip).clicked() {
            self.go_home();
        }
        self.find_and_inbox(ui, s);
        ui.add_space(8.0);
    }

    /// How many things wait in the inbox, and whether one is urgent.
    fn inbox_mark(&self, ui: &Ui, s: &UiState) -> Option<Mark> {
        let pal = Palette::of(ui.ctx());
        let count = self.put_off_count(s)
            + self.new_notes(s).len()
            + s.notifications.len()
            + arrivals(s).count();
        let urgent = s.notifications.iter().any(|n| n.note.kind == Kind::Urgent);
        (count > 0).then(|| match urgent {
            false => Mark::plain(count.to_string(), pal.route, format!("{count} waiting")),
            true => {
                let text = format!("{count} · Urgent");
                Mark::plain(text.clone(), pal.changed, text)
            }
        })
    }

    /// The rows over the project list that open the search and this. The
    /// inbox's counts what waits.
    fn find_and_inbox(&mut self, ui: &mut Ui, s: &UiState) {
        let pal = Palette::of(ui.ctx());
        let row = |ui: &mut Ui, name: &str, open: bool, mark: Option<&Mark>| {
            let known = UiBuilder::new().scope_id(Id::unique((name, "row")));
            ui.scope_builder(known, |ui| project_row(ui, name, open, mark))
                .inner
        };
        let keys = super::find_sheet::keys();
        let keys = Mark::plain(keys, pal.muted(), keys);
        let open = matches!(self.view.sheet, Sheet::Find(_));
        if row(ui, "Find", open, Some(&keys)).clicked() {
            self.view.sheet = Sheet::Find(Default::default());
        }
        let mark = self.inbox_mark(ui, s);
        let open = self.view.sheet == Sheet::Inbox;
        if row(ui, "Inbox", open, mark.as_ref()).clicked() {
            self.view.sheet = Sheet::Inbox;
        }
    }
}
