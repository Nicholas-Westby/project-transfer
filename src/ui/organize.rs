//! A local arrangement of the rows in a project's Commands section.
use super::{
    App, Sheet, command_fields::named, dialogs, marks, menu, remote_rows, rows, said,
    theme::Palette, widgets,
};
use crate::core::{Action, PeerView, UiState};
use crate::model::groups::{CommandOrder, Group, Row};
use crate::model::{Command, Project, ProjectId};
use crate::protocol::RemoteCommand;
use egui::{Button, Frame, TextEdit, Ui};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub project: ProjectId,
    pub order: CommandOrder,
    pub new_name: String,
}

#[derive(Clone, Copy)]
pub(super) enum Item<'a> {
    Here(&'a Command),
    There(&'a PeerView, &'a RemoteCommand),
}

impl Item<'_> {
    fn name(self) -> String {
        match self {
            Self::Here(c) => c.label.clone(),
            Self::There(peer, c) => format!("{} · {}", c.label, peer.peer.name),
        }
    }

    fn key(self) -> Row {
        match self {
            Self::Here(c) => Row::Here(c.id),
            Self::There(peer, c) => Row::There(peer.peer.id, c.id),
        }
    }
}

pub(super) struct List<'a> {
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
            keys: items.iter().map(|c| c.key()).collect(),
            items: items.into_iter().map(|c| (c.key(), c)).collect(),
        }
    }

    pub(super) fn order(&self, s: &UiState, p: &Project) -> CommandOrder {
        let mut order = s.me.command_order.get(&p.id).cloned().unwrap_or_default();
        order.include(&self.keys);
        order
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
            super::command_search::matches(query, &[&item.name(), description, group])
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

pub(super) fn card(ui: &mut Ui, color: usize, add: impl FnOnce(&mut Ui)) {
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
}

impl App {
    pub(super) fn organize_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        let Some(p) = s.project(d.project) else {
            self.view.sheet = Sheet::None;
            return;
        };
        let list = List::new(s, p);
        d.order.include(&list.keys);
        let r = dialogs::sheet(ui, "organize commands", 540.0, true, |ui| {
            dialogs::sheet_title(ui, "Organize commands");
            dialogs::sheet_body(ui, |ui| {
                super::arrows::row(ui, |ui| {
                    for (alpha, label) in [(false, "Manual order"), (true, "Name (A–Z)")] {
                        if marks::choice(ui, alpha == d.order.alphabetical, label).clicked() {
                            d.order.alphabetical = alpha;
                        }
                    }
                });
                widgets::small_muted(
                    ui,
                    "Sort within each group on this computer. Removing a group keeps its commands.",
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    let r = widgets::field(
                        ui,
                        TextEdit::singleline(&mut d.new_name)
                            .desired_width(252.0)
                            .char_limit(60)
                            .hint_text("New group name"),
                    );
                    named(&r, "New group name", &d.new_name);
                    if ui
                        .add_enabled(d.order.accepts(&d.new_name), Button::new("Add group"))
                        .clicked()
                    {
                        let color = d.order.next_color();
                        d.order.groups.push(Group {
                            name: d.new_name.trim().into(),
                            color,
                            rows: vec![],
                        });
                        d.new_name.clear();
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
                edit(ui, &list, &mut d.order);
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

enum Change {
    Assign(Row, usize),
    Swap(usize, Row, Row),
    Move(usize, usize),
    Remove(usize),
}

fn edit(ui: &mut Ui, list: &List<'_>, order: &mut CommandOrder) {
    let mut change = None;
    let count = order.groups.len();
    let mut names: Vec<_> = order.groups.iter().map(|g| g.name.clone()).collect();
    names.push("Ungrouped".into());
    for index in 0..=count {
        let color = order.groups.get(index).map(|g| g.color);
        let mut body = |ui: &mut Ui| {
            if let Some(g) = order.groups.get_mut(index) {
                ui.horizontal_wrapped(|ui| {
                    let tag = format!("group {}", index + 1);
                    let r = widgets::field(
                        ui,
                        TextEdit::singleline(&mut g.name)
                            .char_limit(60)
                            .desired_width(230.0),
                    );
                    named(&r, &format!("Name of {tag}"), &g.name);
                    if let Some(i) = moves(ui, &tag, index, count) {
                        change = Some(Change::Move(index, i));
                    }
                    if said::named(widgets::quiet(ui, "Remove", None), &format!("Remove {tag}"))
                        .clicked()
                    {
                        change = Some(Change::Remove(index));
                    }
                });
            } else {
                widgets::section(ui, "Ungrouped");
            }
            let alpha = order.alphabetical;
            let items = list.visible(order.list(index), alpha);
            if items.is_empty() {
                widgets::small_muted(ui, "No commands in this group.");
            }
            for (i, item) in items.iter().enumerate() {
                let label = item.name();
                rows::Ends::new(ui, ("organize", item.key()))
                    .wrap()
                    .least(115.0)
                    .show(
                        ui,
                        |ui| ui.label(&label),
                        |ui| {
                            if !alpha && let Some(n) = moves(ui, &label, i, items.len()) {
                                change = Some(Change::Swap(index, item.key(), items[n].key()));
                            }
                            let r = said::named(
                                ui.button("Move to…"),
                                &format!("Move to… for {label}"),
                            );
                            menu::under(&r, &format!("Group for {label}"))
                                .start(index)
                                .show(|ui| {
                                    for (n, name) in names.iter().enumerate() {
                                        if marks::choice(ui, n == index, name).clicked()
                                            && n != index
                                        {
                                            change = Some(Change::Assign(item.key(), n));
                                        }
                                    }
                                });
                        },
                    );
            }
        };
        if let Some(color) = color {
            card(ui, color, body);
        } else {
            body(ui);
        }
    }
    match change {
        Some(Change::Assign(row, to)) => order.move_to(row, to),
        Some(Change::Swap(group, a, b)) => {
            let rows = order.list(group);
            let at = |key| rows.iter().position(|r| *r == key).unwrap();
            let pair = (at(a), at(b));
            rows.swap(pair.0, pair.1);
        }
        Some(Change::Move(from, to)) => order.groups.swap(from, to),
        Some(Change::Remove(i)) => order.loose.extend(order.groups.remove(i).rows),
        None => (),
    }
}

fn moves(ui: &mut Ui, label: &str, i: usize, count: usize) -> Option<usize> {
    let mut to = None;
    for (up, icon, word) in [(true, "↑", "up"), (false, "↓", "down")] {
        let on = if up { i > 0 } else { i + 1 < count };
        if ui
            .add_enabled_ui(on, |ui| {
                widgets::icon_button(ui, icon, &format!("Move {label} {word}"))
            })
            .inner
            .clicked()
        {
            to = Some(if up { i - 1 } else { i + 1 });
        }
    }
    to
}
