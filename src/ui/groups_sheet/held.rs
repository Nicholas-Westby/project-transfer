//! The projects of a group in the sheet of all groups, with their ticks and
//! the menu that moves the ticked ones.

use super::Draft;
use crate::core::UiState;
use crate::model::ProjectId;
use crate::model::outline;
use crate::model::project_groups::ProjectGroups;
use crate::ui::project_groups::To;
use crate::ui::theme::Palette;
use crate::ui::{App, Sheet, focus, group_sheet, links, menu, tick_mark, widgets};
use egui::{RichText, Ui};
use std::collections::HashMap;
use uuid::Uuid;

/// The groups and which projects are right in each, in the list's order.
/// Every group in the sheet asks, so it is worked out once for all of them.
pub(super) struct Held {
    pub groups: ProjectGroups,
    of: HashMap<Option<Uuid>, Vec<(ProjectId, String)>>,
}

impl Held {
    pub fn new(app: &App, s: &UiState) -> Held {
        let groups = app.groups(s).clone();
        let within = groups.groups.iter();
        let within = within.flat_map(|g| g.projects.iter().map(|p| (*p, g.id)));
        // Of a project that a file has in two, the first one counts, as in
        // `ProjectGroups::of`.
        let mut group: HashMap<ProjectId, Uuid> = HashMap::new();
        within.for_each(|(project, id)| _ = group.entry(project).or_insert(id));
        let mut of: HashMap<_, Vec<_>> = HashMap::new();
        for p in app.all_in_order(s) {
            let right_in = of.entry(group.get(&p.id).copied()).or_default();
            right_in.push((p.id, p.name.clone()));
        }
        Held { groups, of }
    }

    /// The projects right in the group `id`, or in Main.
    fn right_in(&self, id: Option<Uuid>) -> &[(ProjectId, String)] {
        self.of.get(&id).map_or(&[], Vec::as_slice)
    }

    /// How many are in the group `id` and in the ones inside it.
    pub fn count(&self, id: Option<Uuid>) -> usize {
        let Some(at) = id.and_then(|id| self.groups.at(id)) else {
            return self.right_in(id).len();
        };
        let all = &self.groups.groups;
        let inside = all[at..outline::end(all, at)].iter();
        inside.map(|g| self.right_in(Some(g.id)).len()).sum()
    }
}

impl App {
    /// The projects of the group `id`, which is open.
    pub(super) fn held_part(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        d: &mut Draft,
        held: &Held,
        id: Option<Uuid>,
    ) {
        let mine = held.right_in(id);
        let deeper = held.count(id) - mine.len();
        let inside = widgets::plural(deeper as u64, "project is", "projects are");
        let inside = (deeper > 0).then(|| format!("{inside} in the groups inside it."));
        if mine.is_empty() {
            widgets::small_muted(ui, inside.unwrap_or("No projects in it.".into()));
            return;
        }
        for (project, name) in mine {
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
        // It stays with the first tick, or what is under it would move from
        // under the pointer.
        widgets::small_muted(ui, "Tick the projects to move to another group.");
        focus::keep(ui, "ticked", |ui| {
            ui.horizontal_wrapped(|ui| self.move_ticked(ui, s, d, mine));
        });
        if let Some(inside) = inside {
            ui.add_space(4.0);
            widgets::small_muted(ui, inside);
        }
    }

    /// The line under the projects `mine`, which moves the ticked ones.
    fn move_ticked(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        d: &mut Draft,
        mine: &[(ProjectId, String)],
    ) {
        let ids = mine.iter().map(|(id, _)| *id);
        let ticked: Vec<ProjectId> = ids.filter(|id| d.ticked.contains(id)).collect();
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
        let route = Palette::of(ui.ctx()).route;
        if widgets::quiet(ui, words, Some(route)).clicked() {
            d.ticked.clear();
            if all {
                d.ticked.extend(mine.iter().map(|(id, _)| *id));
            }
        }
    }
}
