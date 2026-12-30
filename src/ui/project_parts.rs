//! The project list in parts: the projects right in the group it shows,
//! and under a heading for each group in that one the projects there. Home
//! has the same parts, folded as they are in the list.

use super::fold::{self, Heading};
use super::list_width::INDENT;
use super::theme::Palette;
use super::{App, focus, marks, selection, widgets};
use crate::core::UiState;
use crate::model::project_groups::GroupEdit;
use crate::model::{Project, ProjectId};
use egui::{Frame, Margin, Ui};
use uuid::Uuid;

/// How far each level is set in from the one around it.
const STEP: f32 = 10.0;

pub(super) fn set_in(level: usize) -> Frame {
    Frame::new().inner_margin(Margin {
        left: (level as f32 * STEP) as i8,
        ..Margin::ZERO
    })
}

/// Where the parts are drawn.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum On {
    List,
    Home,
}

/// One group of the list.
pub(super) struct Part<'a> {
    /// None for the group that shows, whose name is the list's own title.
    pub heading: Option<(Uuid, String)>,
    level: usize,
    /// Its projects, but for those in the groups in it.
    pub projects: Vec<&'a Project>,
    /// Its heading shows, and what is under that.
    heads: bool,
    pub open: bool,
    /// How many projects are in it and in the groups in it.
    all: usize,
}

impl App {
    /// The parts of the list, from the top down, folded ones too.
    pub(super) fn parts<'a>(&self, s: &'a UiState) -> Vec<Part<'a>> {
        let groups = self.groups(s);
        let list = self.all_in_order(s);
        let of: Vec<Option<Uuid>> = list.iter().map(|p| groups.of(p.id)).collect();
        let part = |(n, part): (usize, crate::model::project_groups::Part)| {
            let held = list.iter().zip(&of).filter(|(_, of)| **of == part.id);
            let name = || groups.get(part.id?).map(|g| (g.id, g.name.clone()));
            Part {
                heading: if n == 0 { None } else { name() },
                level: part.level,
                projects: held.map(|(p, _)| *p).collect(),
                heads: part.heads,
                open: part.open,
                all: 0,
            }
        };
        let mut parts: Vec<Part<'a>> = groups.parts().into_iter().enumerate().map(part).collect();
        for n in 0..parts.len() {
            let level = parts[n].level;
            let inside = parts[n + 1..].iter().take_while(|p| p.level > level);
            let inside: usize = inside.map(|p| p.projects.len()).sum();
            parts[n].all = parts[n].projects.len() + inside;
        }
        parts
    }

    /// The projects of the group the list shows and of the ones in it, in
    /// its order, also those in a folded one.
    pub(super) fn shown<'a>(&self, s: &'a UiState) -> Vec<&'a Project> {
        self.parts(s).into_iter().flat_map(|p| p.projects).collect()
    }

    /// Every project the list has a row for, those only on the other
    /// computer included: they are in no group, so they are under Main.
    pub(super) fn listed(&self, s: &UiState, parts: &[Part<'_>]) -> Vec<ProjectId> {
        let open = parts.iter().filter(|part| part.open);
        let shown: Vec<&Project> = open
            .flat_map(|part| part.projects.iter().copied())
            .collect();
        match self.groups(s).showing() {
            None => selection::listed(s, &shown),
            Some(_) => shown.iter().map(|p| p.id).collect(),
        }
    }

    /// Draws `part`: its heading, and with `rows` what is under it.
    pub(super) fn part(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        part: &Part<'_>,
        on: On,
        rows: impl FnOnce(&mut App, &mut Ui),
    ) {
        let Some((id, name)) = &part.heading else {
            return rows(self, ui);
        };
        if !part.heads {
            return;
        }
        // However many rows come before it.
        focus::keep(ui, ("group part", *id), |ui| {
            set_in(part.level - 1).show(ui, |ui| {
                self.part_heading(ui, s, part, (*id, name), on);
            });
            if !part.open {
                return;
            }
            set_in(part.level).show(ui, |ui| match part.all {
                0 => {
                    ui.horizontal(|ui| {
                        ui.add_space(INDENT);
                        widgets::small_muted(ui, "No projects in it");
                    });
                }
                _ => rows(self, ui),
            });
        });
    }

    /// What a new group with nothing in it shows by: its heading, where the
    /// list shows the group it is in, or else as the group that shows.
    pub(super) fn show_new(&mut self, s: &UiState, id: Uuid) {
        let parts = self.groups(s).parts();
        if !parts.iter().any(|part| part.id == Some(id) && part.heads) {
            self.show_group(s, Some(id));
        }
    }

    fn part_heading(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        part: &Part<'_>,
        (id, name): (Uuid, &str),
        on: On,
    ) {
        let pal = Palette::of(ui.ctx());
        let count = widgets::plural(part.all as u64, "project", "projects");
        let heading = Heading {
            title: name,
            size: if on == On::Home { 15.0 } else { 14.0 },
            color: pal.muted(),
            holds: vec![(count, pal.muted())],
            folded: !part.open,
            place: (on == On::Home).then_some("on Home"),
        };
        let (r, pressed) = fold::heading(ui, &heading);
        // The row that would say which project shows is folded away.
        let groups = self.groups(s);
        let holds = |project| groups.holds(Some(id), project);
        if !part.open && self.view.selected.is_some_and(holds) {
            marks::bar(ui, r.rect);
        }
        if !pressed {
            return;
        }
        self.edit_groups(s, GroupEdit::Fold(id, part.open));
        // Ticks in a list that is out of sight would be transferred unseen.
        if self.view.selection.is_some() {
            let listed = self.listed(s, &self.parts(s));
            if let Some(selection) = &mut self.view.selection {
                selection.ticked.retain(|id| listed.contains(id));
            }
        }
    }
}
