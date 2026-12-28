//! A local arrangement of the rows in a project's Commands section.
use super::{
    App, Sheet, command_fields::named, dialogs, marks, remote_rows, said, second_click::FirstClick,
    theme::Palette, widgets,
};
use crate::core::{Action, UiState};
use crate::model::Project;
use crate::model::groups::{CommandOrder, Row};
use egui::{Button, Frame, Rect, TextEdit, Ui};
use std::collections::HashMap;

mod draft;
mod edit;
mod item;
pub use draft::Draft;
use edit::Next;
pub(super) use item::Item;

pub(super) struct List<'a> {
    s: &'a UiState,
    items: HashMap<Row, Item<'a>>,
    keys: Vec<Row>,
}

impl<'a> List<'a> {
    pub(super) fn new(s: &'a UiState, p: &'a Project) -> Self {
        let mut items: Vec<_> = p
            .commands
            .iter()
            .filter(|c| !c.deleted)
            .map(Item::Here)
            .collect();
        if let Some((peer, remote)) = remote_rows::for_project(s, p.id) {
            items.extend(remote.into_iter().map(|c| Item::There(peer, c)));
        }
        Self {
            s,
            keys: items.iter().map(|c| c.key()).collect(),
            items: items.into_iter().map(|c| (c.key(), c)).collect(),
        }
    }

    pub(super) fn order(&self, s: &UiState, p: &Project) -> CommandOrder {
        let mut order = s.me.command_order.get(&p.id).cloned().unwrap_or_default();
        order.include(&self.keys);
        order
    }

    pub(super) fn all(&self) -> impl Iterator<Item = Item<'a>> + '_ {
        self.items.values().copied()
    }

    pub(super) fn keys(&self) -> impl Iterator<Item = Row> + '_ {
        self.keys.iter().copied()
    }

    pub(super) fn filter(&mut self, ui: &mut Ui, order: &CommandOrder, query: &str) {
        if query.is_empty() {
            return;
        }
        let groups: HashMap<_, _> = order
            .groups
            .iter()
            .flat_map(|g| g.rows.iter().map(|row| (*row, g.name.as_str())))
            .collect();
        self.items.retain(|row, item| {
            let group = groups.get(row).copied().unwrap_or("Ungrouped");
            let description = match item {
                Item::Here(c) => &c.description,
                Item::There(_, c) => &c.description,
            };
            super::command_search::matches(query, &[&item.shown(self.s), description, group])
        });
        super::command_search::count(ui, self.items.len(), self.keys.len());
    }

    pub(super) fn visible(&self, rows: &[Row], alphabetical: bool) -> Vec<Item<'a>> {
        let mut visible: Vec<_> = rows
            .iter()
            .filter_map(|r| self.items.get(r).copied())
            .collect();
        if alphabetical {
            visible.sort_by_cached_key(|c| c.name().to_lowercase());
        }
        visible
    }
}

/// Returns where it is.
pub(super) fn card(ui: &mut Ui, color: usize, add: impl FnOnce(&mut Ui)) -> Rect {
    let pal = Palette::of(ui.ctx());
    let colors = [pal.route, pal.added, pal.changed, pal.removed];
    let accent = colors.get(color).copied().unwrap_or_else(|| {
        // Keep new groups visually distinct beyond the theme's four accents.
        let hue = (color as f32 * 0.618_034).fract();
        let extra = egui::ecolor::Hsva::new(hue, 0.68, 0.90, 1.).into();
        super::theme::contrast::toward(extra, pal.ink, 0., 3., &[pal.ground, pal.surface])
    });
    let rect = Frame::new()
        .inner_margin(10)
        .corner_radius(super::theme::form(ui.ctx()).radius)
        .stroke((1.0, accent))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        })
        .response
        .rect;
    ui.painter().rect_filled(marks::bar_rect(rect), 1, accent);
    ui.add_space(6.0);
    rect
}

impl App {
    pub(super) fn organize_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        let Some(p) = s.project(d.project) else {
            self.view.sheet = Sheet::None;
            return;
        };
        let list = List::new(s, p);
        let saved = s.me.command_order.get(&p.id);
        let changed = d.follow(saved, &list.keys);
        // An edited order goes with Cancel, not with a click beside it.
        let as_saved = !d.edited() && d.new_name.trim().is_empty();
        let r = dialogs::sheet(ui, "organize commands", 540.0, as_saved, |ui| {
            dialogs::sheet_title(ui, "Organize commands");
            // Above the list, which scrolls.
            if changed {
                let r = widgets::caution(
                    ui,
                    "A program changed this order while you were editing it. Save order \
                     replaces its changes with yours. Discard edits shows the new order.",
                );
                said::polite(ui, &r);
                let r = ui.button("Discard edits");
                if r.clicked() {
                    d.begin(saved, &list.keys);
                    if r.has_focus() {
                        d.next = Some(Next::Sort);
                    }
                }
                ui.add_space(6.0);
            }
            dialogs::sheet_body(ui, |ui| {
                super::arrows::row(ui, |ui| {
                    for (alpha, label) in [(false, "Manual order"), (true, "Name (A–Z)")] {
                        let chosen = alpha == d.order.alphabetical;
                        let r = marks::choice(ui, chosen, label);
                        if chosen && d.next == Some(Next::Sort) {
                            r.request_focus();
                        }
                        if r.clicked() {
                            d.order.alphabetical = alpha;
                        }
                    }
                });
                widgets::small_muted(
                    ui,
                    "Sort within each group on this computer. Removing a group keeps its commands.",
                );
                ui.add_space(6.0);
                let mut added = None;
                ui.horizontal_wrapped(|ui| {
                    let r = widgets::field(
                        ui,
                        TextEdit::singleline(&mut d.new_name)
                            .desired_width(252.0)
                            .char_limit(60)
                            .hint_text("New group name"),
                    );
                    named(&r, "New group name", &d.new_name);
                    if d.next == Some(Next::New) {
                        r.request_focus();
                    }
                    let enter = widgets::entered(ui, &r);
                    let fits = d.order.accepts(&d.new_name);
                    let r = ui.add_enabled(fits, Button::new("Add group"));
                    if enter || r.clicked() {
                        added = d.add_group();
                        d.click = FirstClick::on(&r);
                    }
                });
                if !d.new_name.trim().is_empty() && !d.order.accepts(&d.new_name)
                    || !d.order.valid()
                {
                    widgets::error_text(
                        ui,
                        "Give each group a different name. Ungrouped is reserved.",
                    );
                }
                ui.add_space(8.0);
                edit::edit(ui, &list, &mut d.order, added, &mut d.next);
                let id = ui.scope_id().with("second click");
                let all = ui.min_rect();
                if d.click.is_some_and(|c| c.cover(ui, id, all)) {
                    d.click = None;
                }
            });
            dialogs::button_row(
                ui,
                "Save order",
                false,
                d.order.valid() && d.new_name.trim().is_empty(),
            )
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => self.view.sheet = Sheet::None,
            (_, Some(true)) => {
                for g in &mut d.order.groups {
                    g.name = g.name.trim().into();
                }
                self.act(Action::OrderCommands(p.id, d.order));
                self.view.sheet = Sheet::None;
            }
            _ => self.view.sheet = Sheet::Organize(d),
        }
    }
}
