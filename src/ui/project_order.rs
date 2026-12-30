//! The order of this computer's projects in the list: as dragged, as
//! added, by name, or by their latest transfer. The settings keep the
//! choice and the dragged order; only the list reads them.

use super::App;
use super::project_drag::landed;
use super::theme::Palette;
use super::tips::Tips as _;
use super::{menu, widgets};
use crate::core::{Action, UiState};
use crate::model::{Os, Project, ProjectId, ProjectSort};
use egui::{Button, Key, Modifiers, Response, Role, Ui, WidgetInfo};
use std::cmp::Reverse;
use std::time::{Duration, Instant};

/// The menu's sorts, in its order.
pub const SORTS: [(ProjectSort, &str); 4] = [
    (ProjectSort::Manual, "Manual"),
    (ProjectSort::Added, "Order added"),
    (ProjectSort::Name, "Alphabetical"),
    (ProjectSort::Transferred, "Recently transferred"),
];

/// A sort or order just asked for. The list shows it until the settings
/// have it, so a dropped project doesn't jump back while it is saved.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub sort: ProjectSort,
    pub manual: Vec<ProjectId>,
    at: Instant,
}

/// How long the list shows an order the settings haven't taken. Past it,
/// the save failed, the activity strip says why, and the list shows what
/// was saved.
pub(super) const SAVE_WAIT: Duration = Duration::from_secs(3);

/// `projects`, kept in the order added, sorted by `sort`. In manual order,
/// projects never dragged follow those that were.
pub fn sorted<'a>(
    projects: &'a [Project],
    sort: ProjectSort,
    manual: &[ProjectId],
) -> Vec<&'a Project> {
    let mut list: Vec<&Project> = projects.iter().collect();
    // Each sort is stable, so ties stay in the order added.
    match sort {
        ProjectSort::Added => {}
        ProjectSort::Manual => list.sort_by_cached_key(|p| {
            manual
                .iter()
                .position(|id| *id == p.id)
                .unwrap_or(usize::MAX)
        }),
        ProjectSort::Name => list.sort_by_cached_key(|p| p.name.to_lowercase()),
        ProjectSort::Transferred => {
            list.sort_by_key(|p| Reverse(p.last_transfer.as_ref().map(|t| t.at_ms)))
        }
    }
    list
}

/// `all` with the projects of `part`, each in it, in the order `part` has
/// them, in the places they have among them.
fn woven(all: &[ProjectId], part: &[ProjectId]) -> Vec<ProjectId> {
    let mut next = part.iter().copied();
    let place = |id: &ProjectId| match part.contains(id) {
        true => next.next().unwrap_or(*id),
        false => *id,
    };
    all.iter().map(place).collect()
}

impl App {
    /// This computer's projects of every group, in the list's order.
    pub(super) fn all_in_order<'a>(&self, s: &'a UiState) -> Vec<&'a Project> {
        match &self.view.order {
            Some(a) => sorted(&s.projects, a.sort, &a.manual),
            None => sorted(&s.projects, s.me.project_sort, &s.me.project_order),
        }
    }

    /// Forgets the order asked for once the settings have it, or once
    /// they have clearly not taken it.
    pub(super) fn settle_order(&mut self, s: &UiState) {
        if let Some(a) = &self.view.order
            && (a.sort == s.me.project_sort && a.manual == s.me.project_order
                || a.at.elapsed() > SAVE_WAIT)
        {
            self.view.order = None;
        }
    }

    /// Puts the list in manual order, with the group it shows as `shown`
    /// has it. Projects of other groups keep their places in between.
    pub(super) fn ask_order(&mut self, s: &UiState, shown: Vec<ProjectId>) {
        let all: Vec<ProjectId> = self.all_in_order(s).iter().map(|p| p.id).collect();
        let order = woven(&all, &shown);
        self.act(Action::SetProjectOrder(order.clone()));
        self.view.order = Some(Asked {
            sort: ProjectSort::Manual,
            manual: order,
            at: Instant::now(),
        });
    }

    /// Alt with Up or Down on the row `r` of the project `id` moves it a
    /// place, as dragging it there would. egui moves the keyboard with an
    /// arrow only when nothing is held, so it stays on the row.
    pub(super) fn move_keys(&mut self, ui: &Ui, s: &UiState, id: ProjectId, r: &Response) {
        if !r.has_focus() {
            return;
        }
        let step = ui.input_mut(|i| {
            if i.consume_key(Modifiers::ALT, Key::ArrowUp) {
                Some(-1)
            } else if i.consume_key(Modifiers::ALT, Key::ArrowDown) {
                Some(1)
            } else {
                None
            }
        });
        if let Some(step) = step {
            self.move_project(s, id, step);
        }
    }

    /// `id`'s new order a place up (-1) or down (1) in its group, or None
    /// when it is at that end already.
    fn moved(&self, s: &UiState, id: ProjectId, step: isize) -> Option<Vec<ProjectId>> {
        let order: Vec<ProjectId> = self.shown(s).iter().map(|p| p.id).collect();
        let at = order.iter().position(|p| *p == id)?;
        let to = at.checked_add_signed(step)?;
        let groups = self.groups(s);
        let beside = order.get(to).map(|p| groups.of(*p) == groups.of(id));
        beside.filter(|same| *same)?;
        landed(&order, id, to)
    }

    fn move_project(&mut self, s: &UiState, id: ProjectId, step: isize) {
        if let Some(order) = self.moved(s, id, step) {
            self.ask_order(s, order);
        }
    }

    fn ask_sort(&mut self, s: &UiState, sort: ProjectSort) {
        let manual = match &self.view.order {
            Some(a) => a.manual.clone(),
            None => s.me.project_order.clone(),
        };
        self.act(Action::SetProjectSort(sort));
        self.view.order = Some(Asked {
            sort,
            manual,
            at: Instant::now(),
        });
    }

    /// "Sort" over the list, and its menu of orders.
    pub(super) fn sort_button(&mut self, ui: &mut Ui, s: &UiState) {
        let pal = Palette::of(ui.ctx());
        let current = self
            .view
            .order
            .as_ref()
            .map_or(s.me.project_sort, |a| a.sort);
        let button = widgets::quiet(ui, "Sort", Some(pal.route))
            .tip("Choose the order of the projects in this list.");
        let mut picked = None;
        let shown = self.view.selected.and_then(|id| s.project(id));
        let mut step = None;
        let start = SORTS.iter().position(|(sort, _)| *sort == current);
        let menu = menu::under(&button, "Sort").width(220.0);
        menu.start(start.unwrap_or_default()).show(|ui| {
            for (sort, name) in SORTS {
                if super::marks::choice(ui, sort == current, name).clicked() {
                    picked = Some(sort);
                }
            }
            ui.separator();
            if let Some(p) = shown {
                for (by, label) in [(-1, "Move up"), (1, "Move down")] {
                    let can = self.moved(s, p.id, by).is_some();
                    let r = ui.add_enabled(can, Button::new(label));
                    // Which project moves, for a screen reader.
                    let said = format!("{label}, {}", p.name);
                    r.widget_info(|| WidgetInfo::labeled(Role::Button, can, &said));
                    if r.clicked() {
                        step = Some((p.id, by));
                    }
                }
                ui.separator();
            }
            menu::note(ui, &note());
        });
        if let Some(sort) = picked.filter(|p| *p != current) {
            self.ask_sort(s, sort);
        }
        if let Some((id, by)) = step {
            self.move_project(s, id, by);
        }
    }
}

/// How to move a project, under the sorts.
fn note() -> String {
    let alt = match Os::current() {
        Os::MacOs => "Option",
        Os::Windows | Os::Linux => "Alt",
    };
    format!(
        "Drag a project to move it, or press {alt} and Up or Down on its row. The list then \
         keeps your order."
    )
}

#[cfg(test)]
#[path = "project_order_tests.rs"]
mod tests;
