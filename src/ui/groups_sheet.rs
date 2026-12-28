//! The sheet that manages the groups of the project list: their names and
//! order, which projects are in each, and which group goes.

use super::group_sheet;
use super::project_groups::To;
use super::theme::Palette;
use super::{
    App, Confirm, Sheet, card_parts, dialogs, focus, links, menu, rows, said, tick_mark, widgets,
};
use crate::core::UiState;
use crate::model::ProjectId;
use crate::model::project_groups::{GroupEdit, MAIN, ProjectGroups};
use egui::{Response, RichText, Ui};
use std::collections::HashSet;
use uuid::Uuid;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    /// The group whose projects show (Some(None) is Main), and the ones of
    /// them that are ticked.
    open: Option<Option<Uuid>>,
    ticked: HashSet<ProjectId>,
    /// The group that had the keyboard last, in any of its controls.
    keys: Option<Option<Uuid>>,
}

impl Draft {
    /// Opens on Main, for a group that is empty and wants projects.
    pub fn to_move(groups: &ProjectGroups) -> Draft {
        let from = groups
            .showing()
            .map_or_else(|| groups.groups.first().map(|g| g.id), |_| None);
        Draft {
            open: Some(from),
            ..Draft::default()
        }
    }

    /// After `moved` left the group that shows.
    pub fn without(mut self, moved: &[ProjectId]) -> Draft {
        self.ticked.retain(|id| !moved.contains(id));
        self
    }

    /// Opens on the group the list shows.
    pub fn new(groups: &ProjectGroups) -> Draft {
        Draft {
            open: Some(groups.showing().map(|g| g.id)),
            ..Draft::default()
        }
    }

    /// The group whose title gets the keyboard: the control that had it is
    /// off by now or gone, as Move up is at the top and Delete with its
    /// group, after which it is Main's.
    fn takes_keys(&mut self, ui: &Ui, all: &[(Option<Uuid>, String)]) -> Option<Option<Uuid>> {
        // A click takes the keyboard off what has it, and gives it to nothing.
        if ui.input(|i| i.pointer.any_down() || i.pointer.any_click()) {
            self.keys = None;
        }
        let lost = ui.memory(|m| m.focused().is_none());
        let last = self.keys.filter(|_| lost)?;
        Some(last.filter(|id| all.iter().any(|(there, _)| *there == Some(*id))))
    }
}

const WIDTH: f32 = 620.0;

impl App {
    pub(super) fn groups_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        let r = dialogs::sheet(ui, "project groups", WIDTH, true, |ui| {
            dialogs::sheet_title(ui, "Project groups");
            widgets::muted(
                ui,
                "The project list shows one group at a time. Groups change nothing else: every \
                 project stays where it is on disk.",
            );
            ui.add_space(8.0);
            dialogs::sheet_body(ui, |ui| {
                let groups = self.groups(s).clone();
                let named = groups.groups.iter().map(|g| (Some(g.id), g.name.clone()));
                let all: Vec<_> = std::iter::once((None, MAIN.to_string()))
                    .chain(named)
                    .collect();
                let free = self.view.confirm.is_none();
                let to = d.takes_keys(ui, &all).filter(|_| free);
                for (at, (id, name)) in all.iter().enumerate() {
                    focus::keep(ui, ("group", *id), |ui| {
                        card_parts::card(ui, |ui| {
                            let title = self.group_part(ui, s, &mut d, *id, name, (at, all.len()));
                            if to == Some(*id) {
                                title.request_focus();
                            }
                            if focus::inside(ui) {
                                d.keys = Some(*id);
                            }
                        });
                    });
                }
                let has = ui.memory(|m| m.focused());
                if d.keys.is_some() && has.and_then(|id| ui.ctx().read_response(id)).is_none() {
                    ui.ctx().request_repaint();
                }
            });
            ui.add_space(10.0);
            let height = ui.spacing().interact_size.y;
            let buttons = |ui: &mut Ui| {
                let new = ui.button("New group…").clicked();
                (new, widgets::primary(ui, "Done").clicked())
            };
            rows::at_right(ui, "groups buttons", height, buttons).inner
        });
        // What was pressed in a row may have opened something else.
        if !matches!(self.view.sheet, Sheet::ProjectGroups(_)) {
            return;
        }
        let (new, done) = r.inner;
        self.view.sheet = match (new, done || r.dismissed) {
            (true, _) => Sheet::ProjectGroup(group_sheet::Draft::new(vec![]).back_to(&d)),
            (_, true) => Sheet::None,
            _ => Sheet::ProjectGroups(d),
        };
    }

    /// A group with what can be done to it, and its projects while open.
    /// Returns its title.
    fn group_part(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        d: &mut Draft,
        id: Option<Uuid>,
        name: &str,
        (at, all): (usize, usize),
    ) -> Response {
        let pal = Palette::of(ui.ctx());
        let groups = self.groups(s).clone();
        let mine: Vec<(ProjectId, String)> = self
            .all_in_order(s)
            .iter()
            .filter(|p| groups.of(p.id) == id)
            .map(|p| (p.id, p.name.clone()))
            .collect();
        let was = d.open == Some(id);
        let mut open = was;
        let line = ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = links::gap(ui);
            let title = RichText::new(format!("{name} ({})", mine.len())).strong();
            let mark = egui::IdSalt::new("group chevron");
            let room = egui::Atom::custom(mark, egui::Vec2::splat(10.0));
            let button = egui::Button::new((room, title.color(pal.ink)));
            let r = widgets::frameless(ui, button);
            let middle = egui::pos2(r.rect.left() + 5.0, r.rect.center().y);
            widgets::chevron(ui, middle, was, pal.muted());
            open = said::expansion(ui.ctx(), r.id).unwrap_or(was != r.clicked());
            said::expanded(&r, open);
            let Some(id) = id else {
                return r;
            };
            let act = |ui: &mut Ui, on: bool, words: &str, color| {
                let button = egui::Button::new(RichText::new(words).color(color));
                let r = widgets::frameless_if(ui, on, button);
                said::named(r, &format!("{words} {name}")).clicked()
            };
            if act(ui, true, "Rename", pal.route) {
                let draft = group_sheet::Draft::renaming(id, name).back_to(d);
                self.view.sheet = Sheet::ProjectGroup(draft);
            }
            // Main is always the first.
            if act(ui, at > 1, "Move up", pal.route) {
                self.edit_groups(s, GroupEdit::Shift(id, true));
            }
            if act(ui, at + 1 < all, "Move down", pal.route) {
                self.edit_groups(s, GroupEdit::Shift(id, false));
            }
            if act(ui, true, "Delete", pal.removed) {
                self.view.confirm = Some(Confirm::DeleteGroup(id));
            }
            r
        });
        let title = line.inner;
        if open != was {
            d.open = open.then_some(id);
            d.ticked.clear();
        }
        if !open {
            return title;
        }
        if mine.is_empty() {
            widgets::small_muted(ui, "No projects in it.");
            return title;
        }
        for (project, name) in &mine {
            let mut on = d.ticked.contains(project);
            let tick = |ui: &mut Ui| tick_mark::checkbox(ui, &mut on, name);
            if focus::keep(ui, project, tick).changed() {
                match on {
                    true => d.ticked.insert(*project),
                    false => d.ticked.remove(project),
                };
            }
        }
        ui.add_space(4.0);
        let ticked: Vec<ProjectId> = mine
            .iter()
            .map(|(id, _)| *id)
            .filter(|id| d.ticked.contains(id))
            .collect();
        if ticked.is_empty() {
            widgets::small_muted(ui, "Tick the projects to move to another group.");
        }
        let row = |ui: &mut Ui| {
            ui.add_enabled_ui(!ticked.is_empty(), |ui| {
                let label = match ticked.len() {
                    0 => "Move ticked projects".to_string(),
                    n => format!("Move {}", widgets::plural(n as u64, "project", "projects")),
                };
                let r = widgets::dropdown(ui, RichText::new(&label), true);
                let mut to = None;
                menu::under(&r, &label).show(|ui| to = self.move_items(ui, s, &ticked));
                match to {
                    Some(To::New) => {
                        let draft = group_sheet::Draft::new(ticked.clone()).back_to(d);
                        self.view.sheet = Sheet::ProjectGroup(draft);
                    }
                    Some(to) => {
                        self.send_to(s, ticked.clone(), to, false);
                        d.ticked.clear();
                    }
                    None => {}
                }
            });
            links::room(ui);
            let (words, all) = match ticked.len() == mine.len() {
                true => ("Clear ticks", false),
                false => ("Tick all", true),
            };
            if widgets::quiet(ui, words, Some(pal.route)).clicked() {
                d.ticked.clear();
                if all {
                    d.ticked.extend(mine.iter().map(|(id, _)| *id));
                }
            }
        };
        // The line over it goes with the first tick.
        focus::keep(ui, "ticked", |ui| ui.horizontal_wrapped(row));
        title
    }
}
