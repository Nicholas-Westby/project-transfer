//! The left column: every project, in the order chosen, the way to add
//! one, and boxes to tick several to transfer together. A starred project
//! carries a mark once checked for changes (`changes_words`).

use super::changes_words::{self, Mark};
use super::links;
use super::list_width::{INDENT, MARGIN};
use super::project_parts::On;
use super::project_rows::{project_row, tick_button};
use super::selection::Selection;
use super::theme::Palette;
use super::theme::decor::{self, Part};
use super::tips::Tips as _;
use super::widgets;
use super::{App, focus, list_edge, menu, rows, unasked};
use crate::core::UiState;
use crate::model::project_groups::GroupEdit;
use crate::model::{ListWidth, Os, Project, ProjectId};
use egui::{Frame, Id, Margin, Panel, Rect, Response, ScrollArea, Ui, UiBuilder};

/// A list lower than this scrolls the way to Home along with its projects.
const LOW: f32 = 380.0;
/// One lower than this gives up most of its margins, so that a project shows
/// between its heading and New project.
const TIGHT: f32 = 220.0;

impl App {
    /// Returns how a resizable list's edge looks, to draw over the project.
    pub(super) fn projects_list(&mut self, ui: &mut Ui, s: &UiState) -> Option<list_edge::Look> {
        let pal = Palette::of(ui.ctx());
        let size = self.list_size(ui, s);
        let tight = ui.available_height() < TIGHT;
        let margin = Margin::symmetric(MARGIN, if tight { 8 } else { 18 });
        // Under the heading, over the buttons, and all that these take.
        let (over, under, foot) = if tight {
            (0.0, 4.0, 40.0)
        } else {
            (6.0, 8.0, 48.0)
        };
        let list = Panel::left("projects")
            .resizable(false)
            .exact_size(size.width)
            .show_separator_line(false)
            .frame(Frame::new().fill(pal.list).inner_margin(margin))
            .show(ui, |ui| {
                decor::part(ui, Part::List, margin, |ui| {
                    self.settle_drag(ui, s);
                    let parts = self.parts(s);
                    let listed = self.listed(s, &parts);
                    // A low window has no room for it over the list, where
                    // it would push New project out of sight.
                    let low = ui.available_height() < LOW;
                    match low {
                        false => self.home_row(ui, s),
                        // What follows keeps its ids, and so the keyboard.
                        true => ui.skip_ahead_auto_ids(1),
                    }
                    // With Home over it or not, its controls keep the keyboard.
                    focus::keep(ui, "list header", |ui| {
                        self.list_header(ui, s, listed.len());
                    });
                    ui.add_space(over);
                    // What a look draws round the shown row egui cuts at the area's ends.
                    let room = super::theme::form(ui.ctx()).row_room;
                    // A low window keeps New project in view, with a row and
                    // a half over it, or a little less under the bar of what
                    // is on. At high zoom the tour needs the button
                    // in view even when there is room for only part of a row.
                    let least = if s.continuous.is_empty() { 48. } else { 40. };
                    let mut list = ScrollArea::vertical().min_scrolled_height(least);
                    if self.tour.playing() {
                        list = list.min_scrolled_height(12.).id_salt("tour list");
                    }
                    super::scroll::show(
                        ui,
                        list.auto_shrink([false, true])
                            .max_height(ui.available_height() - foot)
                            .content_margin(Margin::symmetric(0, room)),
                        |ui| {
                            match low {
                                true => self.home_line(ui, s),
                                false => ui.skip_ahead_auto_ids(1),
                            }
                            let from = ui.cursor().min;
                            let mut first = 0;
                            for part in &parts {
                                self.part(ui, s, part, On::List, |app, ui| {
                                    app.part_rows(ui, s, &part.projects, first, &listed);
                                });
                                first += part.projects.len();
                            }
                            if !listed.is_empty() {
                                let rows = Rect::from_min_max(from, ui.min_rect().max);
                                super::tour::mark_at(ui, super::tour::Target::List, rows);
                            }
                            if self.groups(s).showing().is_none() {
                                self.remote_projects(ui, s, &listed);
                            }
                            self.drag_over(ui, s);
                        },
                    );
                    ui.add_space(under);
                    ui.horizontal(|ui| {
                        let add = ui.button("New project");
                        super::tour::mark(ui, super::tour::Target::New, &add);
                        if add.clicked() {
                            self.start_new_project();
                        }
                        links::room(ui);
                        super::tour::offer(ui, super::tour::Topic::Projects);
                    });
                })
            });
        let resizable = matches!(self.width_setting(s), ListWidth::Resizable(_));
        resizable.then(|| self.list_edge(ui, list.response.rect, size))
    }

    /// The rows of `projects`, a group of the list, the first of them at
    /// `first` in it.
    fn part_rows(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        projects: &[&Project],
        first: usize,
        listed: &[ProjectId],
    ) {
        let pal = Palette::of(ui.ctx());
        if self.view.selection.is_some() {
            for p in projects {
                let mark = changes_words::mark(s, p.id, &pal);
                let r = self.tick_row(ui, p.id, &p.name, mark.as_ref(), listed);
                if let Some(r) = r {
                    self.project_menu(s, p.id, &r);
                    self.focus_row(p.id, &r);
                }
            }
            return;
        }
        // Only the rows beside a dragged one part for it.
        let parting = projects.iter().any(|p| self.held(p.id));
        if parting {
            self.find_place(ui, first, projects.len() - 1);
        }
        // The dragged one has none.
        let rows = projects.iter().filter(|p| !self.held(p.id));
        let rows: Vec<&&Project> = rows.collect();
        for (place, p) in (first..).zip(&rows) {
            if parting {
                self.gap(ui, place);
            }
            let selected = self.view.selected == Some(p.id);
            let mark = changes_words::mark(s, p.id, &pal);
            // Known by its project alone, not its place, so a drag and the
            // keyboard hold on to it as it moves.
            let known = UiBuilder::new().scope_id(Id::unique(("project row", p.id)));
            let r = ui.scope_builder(known, |ui| {
                project_row(ui, &p.name, selected, mark.as_ref())
            });
            if selected {
                unasked::shown(ui.ctx(), r.inner.id);
            }
            if r.inner.clicked() && !menu::control_clicked(&r.inner) {
                self.clicked(ui, p.id, listed);
            }
            self.drag_row(ui, p.id, &r.inner, place);
            self.move_keys(ui, s, p.id, &r.inner);
            self.project_menu(s, p.id, &r.inner);
            self.focus_row(p.id, &r.inner);
        }
        if parting {
            self.gap(ui, first + rows.len());
        }
    }

    /// The title, which swaps between groups, the way to sort the projects,
    /// and the way into ticking several of them and back out.
    fn list_header(&mut self, ui: &mut Ui, s: &UiState, listed: usize) {
        let pal = Palette::of(ui.ctx());
        ui.horizontal(|ui| {
            ui.add_space(INDENT);
            // Up to the checks and the links at the row's end.
            let end = rows::width(ui, "list header").unwrap_or_default() + links::REACH;
            let room = ui.available_width() - end - ui.spacing().item_spacing.x;
            self.groups_button(ui, s, room.max(48.0));
            rows::at_end(ui, "list header", links::REACH, |ui| {
                ui.spacing_mut().item_spacing.x = links::gap(ui);
                // One takes the place of the other, and its keyboard.
                let ticking = |ui: &mut Ui, text: &str| {
                    focus::keep(ui, "ticking", |ui| {
                        widgets::quiet(ui, text, Some(pal.route))
                    })
                };
                if self.view.selection.is_some() {
                    let stop = ticking(ui, "Stop selecting")
                        .tip("Clear the ticks and show one project again.");
                    if stop.clicked() {
                        self.view.selection = None;
                    }
                    return;
                }
                if self.shown(s).len() > 1 {
                    self.sort_button(ui, s);
                }
                if listed > 1 {
                    let key = match Os::current() {
                        Os::MacOs => "Cmd",
                        Os::Windows | Os::Linux => "Ctrl",
                    };
                    let select = ticking(ui, "Select").tip(format!(
                        "Tick several projects to push, pull, sync or move them together. \
                             {key}-click or Shift-click a project to start ticking too."
                    ));
                    if select.clicked() {
                        self.view.selection = Some(Selection::default());
                    }
                }
            });
        });
    }

    /// Keeps a valid project selected, so a fresh list opens the first one
    /// it shows.
    pub(super) fn keep_selection(&mut self, s: &UiState) {
        self.follow_batch(s);
        if let Some((from, to)) = self.view.follow
            && s.project(from).is_none()
            && s.project(to).is_some()
        {
            if self.view.selected == Some(from) {
                self.view.selected = Some(to);
            }
            self.follow_groups(s, from, to);
            self.view.follow = None;
        }
        if let Some((name, path, known)) = &self.view.creating
            && let Some(p) = s.projects.iter().find(|p| {
                &p.name == name
                    && !known.contains(&p.id)
                    && p.folders
                        .iter()
                        .any(|f| f.local_path.as_ref() == Some(path))
            })
        {
            self.view.selected = Some(p.id);
            self.view.creating = None;
            // It joins the group that shows.
            let group = self.groups(s).showing().map(|g| g.id);
            if group.is_some() {
                self.edit_groups(s, GroupEdit::Move(vec![p.id], group));
            }
        }
        if let Some(id) = self.view.select_when_added
            && s.project(id).is_some()
        {
            self.view.selected = Some(id);
            self.view.select_when_added = None;
        }
        match self.view.selected.filter(|id| s.project(*id).is_some()) {
            Some(id) => self.show_its_group(s, id),
            // Home shows.
            None => self.view.selected = None,
        }
    }

    /// Gives the keyboard to `r`, the row of `id`, if that is where it goes.
    fn focus_row(&mut self, id: ProjectId, r: &Response) {
        if self.view.row_focus == Some(id) {
            self.view.row_focus = None;
            r.request_focus();
        }
    }

    /// A project's row clicked while one project shows: a Ctrl-click (Cmd
    /// on a Mac) or Shift-click starts ticking, with the one showing.
    pub(super) fn clicked(&mut self, ui: &Ui, id: ProjectId, listed: &[ProjectId]) {
        let m = ui.input(|i| i.modifiers);
        if !(m.command || m.shift) {
            self.view.selected = Some(id);
            self.view.rename_project = None;
            return;
        }
        let shown = self.view.selected.filter(|s| listed.contains(s));
        let mut sel = Selection {
            ticked: shown.into_iter().collect(),
            anchor: shown,
        };
        if m.shift {
            sel.extend(listed, id);
        } else if !sel.ticked.contains(&id) {
            sel.toggle(id);
        }
        self.view.selection = Some(sel);
    }

    /// A row with a box to tick, while several projects can be ticked.
    pub(super) fn tick_row(
        &mut self,
        ui: &mut Ui,
        id: ProjectId,
        name: &str,
        mark: Option<&Mark>,
        listed: &[ProjectId],
    ) -> Option<Response> {
        let sel = self.view.selection.as_mut()?;
        let ticked = sel.ticked.contains(&id);
        let r = tick_button(ui, name, mark, ticked);
        if r.clicked() && !menu::control_clicked(&r) {
            if ui.input(|i| i.modifiers.shift) {
                sel.extend(listed, id);
            } else {
                sel.toggle(id);
            }
        }
        Some(r)
    }
}
