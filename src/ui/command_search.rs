//! One filter for the project and one for the list of remote commands.
//! Never change the saved order or fold the output of a future run.
use super::command_fields::named;
use super::first_result::Enter;
use super::organize::Item;
use super::tips::Tips as _;
use super::{said, widgets};
use crate::core::UiState;
use crate::plain::caseless;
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
        let wide = (ui.available_width() - 10.).min(widest(ui, label));
        self.field_as_wide(ui, scope, label, wide);
    }

    /// `field`, `wide` within its margin.
    pub fn field_as_wide(&mut self, ui: &mut Ui, scope: Uuid, label: &str, wide: f32) {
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
        let r = widgets::field(
            ui,
            TextEdit::singleline(&mut self.text)
                .id(id)
                .hint_text(
                    egui::RichText::new(label).color(super::theme::Palette::of(ui.ctx()).muted()),
                )
                .desired_width(wide.max(80.)),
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

    /// How wide `field_as_wide` can be in `room`, with space beside it for
    /// Clear. None where it would cut `label` short.
    pub fn fits(ui: &Ui, label: &str, room: f32) -> Option<f32> {
        let clear = super::links::gap(ui) + widgets::text_width(ui, "Clear");
        let wide = room - 10. - clear - super::links::REACH;
        (wide >= widgets::text_width(ui, label)).then_some(wide.min(widest(ui, label)))
    }

    /// Has the field of `scope` look for `text` once it shows.
    pub fn show(&mut self, scope: Uuid, text: String) {
        self.scope = Some(scope);
        self.text = text;
    }

    pub fn query(&self) -> String {
        caseless(self.text.trim())
    }
}

/// As wide as what the field says while it is empty, in a window with room.
fn widest(ui: &Ui, label: &str) -> f32 {
    (widgets::text_width(ui, label) + 24.).max(178.)
}

pub fn matches(query: &str, fields: &[&str]) -> bool {
    if query.is_empty() {
        return true;
    }
    let text = caseless(&fields.join(" "));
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
