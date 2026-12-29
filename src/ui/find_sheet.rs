//! "Find anything", with Ctrl K or Cmd K: one field for projects,
//! commands, folders, groups, settings and sheets (`find_hits`).

use super::find_hits::{Goes, Hit, find};
use super::theme::Palette;
use super::widgets;
use super::{
    App, Sheet, dialogs, focus, groups_sheet, help, marks, said, scratchpad, settings, sheets,
};
use crate::core::{Action, TransferState, UiState};
use crate::model::Os;
use egui::text::LayoutJob;
use egui::{Align, Atom, FontSelection, Key, Layout, Modifiers, Response, RichText, TextEdit, Ui};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    text: String,
    /// The hit that Enter goes to.
    at: usize,
    /// The wheel turned in the frame before.
    rolled: bool,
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
            && s.pair_prompt.is_none()
            && s.pairing.is_none()
            && s.approvals.is_empty()
            && !self.tour.playing();
        if free && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
            self.view.sheet = Sheet::Find(Draft::default());
        }
    }

    pub(super) fn find_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        let mut go = None;
        let r = dialogs::sheet(ui, "find", 560.0, true, |ui| {
            dialogs::sheet_title(ui, "Find anything");
            // Before the field, which would move its cursor by them.
            let moved = ui.input_mut(|i| {
                let down = i.consume_key(Modifiers::NONE, Key::ArrowDown);
                let up = i.consume_key(Modifiers::NONE, Key::ArrowUp);
                i32::from(down) - i32::from(up)
            });
            let edit = TextEdit::singleline(&mut d.text)
                .hint_text("A project, command, folder or setting")
                .desired_width(f32::INFINITY);
            let field = widgets::field(ui, edit);
            said::field(ui, &field, "What to find");
            if ui.memory(|m| m.focused().is_none()) {
                field.request_focus();
            }
            if field.changed() {
                d.at = 0;
            }
            let (hits, more) = find(s, self.groups(s), &d.text);
            let last = hits.len().saturating_sub(1);
            d.at = d.at.saturating_add_signed(moved as isize).min(last);
            // The pointer chooses by moving, not by where it was left. So
            // does the wheel, which moves the list under it: else Enter
            // would go to a row out of sight. The list is where the wheel
            // left it one frame later.
            let (points, rolls) = ui.input(|i| {
                let none = egui::Vec2::ZERO;
                (i.pointer.delta() != none, i.smooth_scroll_delta() != none)
            });
            let rolled = std::mem::replace(&mut d.rolled, rolls) || rolls;
            if rolls {
                ui.ctx().request_repaint();
            }
            let follow = moved != 0 || field.changed();
            let pointed = points || (rolled && !follow);
            ui.add_space(6.0);
            dialogs::sheet_body(ui, |ui| {
                for (i, h) in hits.iter().enumerate() {
                    let r = line(ui, h, i == d.at);
                    if follow && i == d.at {
                        r.scroll_to_me(None);
                    }
                    if r.clicked() {
                        go = Some(h.goes.clone());
                    } else if pointed && ui.rect_contains_pointer(r.rect) && i != d.at {
                        d.at = i;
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
                go = hits.get(d.at).map(|h| h.goes.clone()).or(go.take());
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
    let muted = Palette::of(ui.ctx()).muted();
    let r = ui
        .push_id((&h.title, &h.detail), |ui| {
            if !chosen {
                // A second lit row, under a pointer at rest, would read as
                // chosen too.
                let looks = &mut ui.visuals_mut().widgets;
                looks.hovered = looks.inactive;
            }
            // As wide as the sheet, with what it is at the right.
            ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
                let title = RichText::new(&h.title);
                let detail = RichText::new(&h.detail).small().color(muted);
                let gaps = 2.0 * (ui.spacing().button_padding.x + ui.spacing().item_spacing.x);
                let needs = widgets::text_width(ui, title.clone())
                    + widgets::text_width(ui, detail.clone())
                    + gaps;
                if needs <= ui.available_width() {
                    return marks::choice(ui, chosen, (title, Atom::grow(), detail));
                }
                // Side by side, a long path would leave the title no room.
                let mut both = LayoutJob::default();
                let font = FontSelection::Default;
                title.append_to(&mut both, ui.style(), font.clone(), Align::Min);
                both.append("\n", 0.0, Default::default());
                detail.append_to(&mut both, ui.style(), font, Align::Min);
                marks::choice(ui, chosen, (both, Atom::grow()))
            })
            .inner
        })
        .inner;
    focus::note(ui, r.id, r.rect);
    said::named(r, &format!("{}. {}", h.title, h.detail))
}
