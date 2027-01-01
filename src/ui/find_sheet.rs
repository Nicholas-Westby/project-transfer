//! "Find anything", with Ctrl K or Cmd K: one field for projects,
//! commands, folders, groups, settings and sheets (`find_hits`).

use super::find_hits::{Goes, Hit, find};
use super::found_rows::{Lit, arrows, row};
use super::widgets;
use super::{App, Sheet, dialogs, focus, groups_sheet, help, said, scratchpad, settings, sheets};
use crate::core::{Action, TransferState, UiState};
use crate::model::Os;
use egui::{Key, Modifiers, Response, TextEdit, Ui};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    text: String,
    /// The hit that Enter goes to.
    lit: Lit,
}

/// The keys that open it, for a tip.
pub(super) fn keys() -> &'static str {
    match Os::current() {
        Os::MacOs => "Cmd K",
        Os::Windows | Os::Linux => "Ctrl K",
    }
}

impl App {
    /// Opens it on its keys, unless something is open that asks first, or
    /// is about to open.
    pub(super) fn find_keys(&mut self, ui: &Ui, s: &UiState) {
        let free = !sheets::any(ui.ctx())
            && self.view.sheet == Sheet::None
            && self.view.confirm.is_none()
            && matches!(s.transfer, TransferState::Idle)
            && self.pair_asks(s).is_none()
            && s.pairing.is_none()
            && s.approvals.iter().all(|a| self.view.later.contains(&a.id))
            && !self.tour.open_now();
        if free && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
            self.view.sheet = Sheet::Find(Draft::default());
        }
    }

    pub(super) fn find_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        let mut go = None;
        let r = dialogs::sheet(ui, "find", 560.0, true, |ui| {
            dialogs::sheet_title(ui, "Find anything");
            let moved = arrows(ui);
            let edit = TextEdit::singleline(&mut d.text)
                .hint_text("A project, command, folder or setting")
                .desired_width(f32::INFINITY);
            let field = widgets::field(ui, edit);
            said::field(ui, &field, "What to find");
            if ui.memory(|m| m.focused().is_none()) {
                field.request_focus();
            }
            if field.changed() {
                d.lit.at = 0;
            }
            let (hits, more) = find(s, self.groups(s), &d.text);
            let last = hits.len().saturating_sub(1);
            d.lit.at = d.lit.at.saturating_add_signed(moved).min(last);
            let follow = moved != 0 || field.changed();
            let pointed = d.lit.pointed(ui, follow);
            ui.add_space(6.0);
            dialogs::sheet_body(ui, |ui| {
                for (i, h) in hits.iter().enumerate() {
                    let r = line(ui, h, i == d.lit.at);
                    if follow && i == d.lit.at {
                        r.scroll_to_me(None);
                    }
                    if r.clicked() {
                        go = Some(h.goes.clone());
                    } else if pointed && ui.rect_contains_pointer(r.rect) && i != d.lit.at {
                        d.lit.at = i;
                        ui.ctx().request_repaint();
                    }
                }
                let count = match (hits.len(), more) {
                    (0, _) => format!("Nothing matches “{}”.", d.text.trim()),
                    (_, 0) => String::new(),
                    (_, n) => format!("{n} more. Keep typing to narrow them down."),
                };
                if !count.is_empty() {
                    let r = widgets::small_muted(ui, count);
                    said::polite(ui, &r);
                }
            });
            if widgets::entered(ui, &field) {
                go = hits.get(d.lit.at).map(|h| h.goes.clone()).or(go.take());
            }
        });
        self.view.sheet = match r.dismissed {
            true => Sheet::None,
            false => Sheet::Find(d),
        };
        if let Some(goes) = go {
            self.view.sheet = Sheet::None;
            self.goes(s, goes);
        }
    }

    fn goes(&mut self, s: &UiState, goes: Goes) {
        match goes {
            Goes::Home => self.show_project(None),
            Goes::Project(id) => self.show_project(Some(id)),
            Goes::Command(id, label) => {
                self.show_project(Some(id));
                self.view.command_search.show(id, label);
            }
            Goes::RemoteCommands => self.view.sheet = Sheet::RemoteCommands,
            Goes::Reveal(p, f) => self.act(Action::RevealFolder(p, f)),
            Goes::Group(to) => {
                self.show_project(None);
                self.show_group(s, to);
            }
            Goes::ManageGroups => {
                let draft = groups_sheet::Draft::new(self.groups(s));
                self.view.sheet = Sheet::ProjectGroups(draft);
            }
            Goes::NewProject => self.start_new_project(),
            Goes::Setting(title) => {
                let draft = settings::Draft::searching(&s.me, &title);
                self.view.sheet = Sheet::Settings(draft);
            }
            Goes::Settings => {
                self.view.sheet = Sheet::Settings(settings::Draft::from(&s.me));
            }
            Goes::Scratchpad => self.open_scratchpad(s),
            Goes::Inbox => self.view.sheet = Sheet::Inbox,
            Goes::Computers => self.view.sheet = Sheet::Computers,
            Goes::Help => self.view.sheet = Sheet::Help(help::Draft::default()),
            Goes::HelpOn(text) => self.view.sheet = Sheet::Help(help::Draft::searching(text)),
        }
    }

    /// Shows a project, or Home.
    pub(super) fn show_project(&mut self, id: Option<crate::model::ProjectId>) {
        // Asked for by a key as often as not, so its row takes the keyboard.
        self.view.row_focus = id;
        self.view.selected = id;
        self.view.selection = None;
        self.view.rename_project = None;
    }

    pub(super) fn open_scratchpad(&mut self, s: &UiState) {
        let seen = s.scratchpad.iter().map(|e| (e.id, e.now.number));
        self.view.notes_seen = seen.collect();
        self.view.sheet = Sheet::Scratchpad(scratchpad::Draft::opened(s));
    }

    /// The scratchpad on the note `id`. The others that came stay new.
    pub(super) fn open_note(&mut self, s: &UiState, id: uuid::Uuid) {
        self.view.sheet = Sheet::Scratchpad(scratchpad::Draft::at(s, id));
    }
}

/// One hit, lit up where it is `chosen`: Enter goes there.
fn line(ui: &mut Ui, h: &Hit, chosen: bool) -> Response {
    let r = ui
        .push_id((&h.title, &h.detail), |ui| {
            row(ui, chosen, &h.title, &h.detail)
        })
        .inner;
    focus::note(ui, r.id, r.rect);
    said::named(r, &format!("{}. {}", h.title, h.detail))
}
