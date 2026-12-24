//! One filter for the project and one for the list of remote commands.
//! Never change the saved order or fold the output of a future run.
use super::command_fields::named;
use super::first_result::Enter;
use super::organize::Item;
use super::tips::Tips as _;
use super::{said, widgets};
use crate::core::UiState;
use egui::{Align, Key, Modifiers, TextEdit, Ui};
use std::collections::HashSet;
use uuid::Uuid;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Search {
    scope: Option<Uuid>,
    text: String,
    pub enter: Enter,
}

impl Search {
    pub fn field(&mut self, ui: &mut Ui, scope: Uuid, label: &str) {
        if self.scope.replace(scope) != Some(scope) {
            self.text.clear();
        }
        let layer = ui.layer_id();
        let front = ui.memory(|m| m.allows_interaction(layer));
        let id = ui.make_persistent_id(("search commands", scope));
        // egui drops focus on Escape before drawing the field. Consume
        // the first press here so the remote sheet stays open as well.
        if front
            && !self.text.is_empty()
            && ui.memory(|m| m.has_focus(id) || m.had_focus_last_frame(id))
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.text.clear();
            ui.memory_mut(|m| m.request_focus(id));
        }
        // As wide as what it says while it is empty, in a window with room.
        let most = (widgets::text_width(ui, label) + 24.).max(178.);
        let r = widgets::field(
            ui,
            TextEdit::singleline(&mut self.text)
                .id(id)
                .hint_text(
                    egui::RichText::new(label).color(super::theme::Palette::of(ui.ctx()).muted()),
                )
                .desired_width((ui.available_width() - 10.).clamp(80., most)),
        );
        super::tour::mark(ui, super::tour::Target::Search, &r);
        named(&r, label, &self.text);
        self.enter.field(ui, &r);
        if front && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            r.request_focus();
            r.scroll_to_me(Some(Align::Min));
        }
        if !self.text.is_empty() {
            super::links::room(ui);
            let clear = widgets::quiet(ui, "Clear", None);
            if said::named(clear, &format!("Clear {}", label.to_lowercase())).clicked() {
                self.text.clear();
                r.request_focus();
            }
        }
    }

    pub fn query(&self) -> String {
        self.text.trim().to_lowercase()
    }
}

pub fn matches(query: &str, fields: &[&str]) -> bool {
    if query.is_empty() {
        return true;
    }
    let text = fields.join(" ").to_lowercase();
    query.split_whitespace().all(|w| text.contains(w))
}

pub fn count(ui: &mut Ui, found: usize, total: usize) {
    let text = if found == 0 {
        "No matching commands. Try another search or clear it.".into()
    } else {
        format!("Showing {found} of {total} commands")
    };
    let r = widgets::small_muted(ui, text);
    said::polite(ui, &r);
}

pub(super) fn collapse<'a>(
    ui: &mut Ui,
    s: &UiState,
    rows: impl Iterator<Item = Item<'a>>,
    hidden: &mut HashSet<Uuid>,
) {
    let ids: Vec<_> = rows.filter_map(|item| item.run(s)).map(|r| r.id).collect();
    if ids.is_empty() {
        return;
    }
    let open = ids.iter().any(|id| !hidden.contains(id));
    let (verb, tip) = if open {
        (
            "Collapse all",
            "Hide all output in this list, including filtered commands. Running commands continue.",
        )
    } else {
        (
            "Expand all",
            "Show all output in this list, including filtered commands.",
        )
    };
    super::links::room(ui);
    let r = widgets::quiet(ui, verb, None).tip(tip);
    let r = said::named(r, &format!("{verb} command output"));
    said::expanded(&r, open);
    if said::expansion(ui.ctx(), r.id).map_or_else(|| r.clicked(), |want| want != open) {
        if open {
            hidden.extend(ids);
        } else {
            for id in ids {
                hidden.remove(&id);
            }
        }
    }
}
