//! The order of this computer's projects in the list: as dragged, as
//! added, by name, or by their latest transfer. The settings keep the
//! choice and the dragged order; only the list reads them.

use super::App;
use super::theme::Palette;
use super::{menu, widgets};
use crate::core::{Action, UiState};
use crate::model::{Project, ProjectId, ProjectSort};
use egui::{Button, Ui};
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

impl App {
    /// This computer's projects in the list's order.
    pub(super) fn shown<'a>(&self, s: &'a UiState) -> Vec<&'a Project> {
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

    /// Puts the list in manual order, as `order` has it.
    pub(super) fn ask_order(&mut self, order: Vec<ProjectId>) {
        self.act(Action::SetProjectOrder(order.clone()));
        self.view.order = Some(Asked {
            sort: ProjectSort::Manual,
            manual: order,
            at: Instant::now(),
        });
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
            .on_hover_text("Choose the order of the projects in this list.");
        let mut picked = None;
        menu::under(&button, "Sort").width(220.0).show(|ui| {
            for (sort, name) in SORTS {
                if ui.add(Button::selectable(sort == current, name)).clicked() {
                    picked = Some(sort);
                }
            }
            ui.separator();
            menu::note(
                ui,
                "Drag a project to move it. The list then keeps your order.",
            );
        });
        if let Some(sort) = picked.filter(|p| *p != current) {
            self.ask_sort(s, sort);
        }
    }
}

#[cfg(test)]
#[path = "project_order_tests.rs"]
mod tests;
