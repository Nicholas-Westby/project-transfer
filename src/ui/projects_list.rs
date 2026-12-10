//! The left column: every project, in the order chosen, the way to add
//! one, and boxes to tick several to transfer together. A starred project
//! carries a mark once checked for changes (`changes_words`).

use super::changes_words::{self, Mark};
use super::list_width::{MARGIN, TICK};
use super::selection::{self, Selection};
use super::theme::{CONTROL_RADIUS, Palette, semibold};
use super::widgets;
use super::{App, list_edge, rows};
use super::{links, tick_mark};
use crate::core::UiState;
use crate::model::{ListWidth, Os, ProjectId};
use egui::{
    Atoms, Button, CornerRadius, FontId, Frame, Id, Margin, Panel, RichText, Role, ScrollArea,
    Sense, Ui, UiBuilder, Vec2, WidgetInfo,
};

impl App {
    /// Returns how a resizable list's edge looks, to draw over the project.
    pub(super) fn projects_list(&mut self, ui: &mut Ui, s: &UiState) -> Option<list_edge::Look> {
        let pal = Palette::of(ui.ctx());
        let size = self.list_size(ui, s);
        let list = Panel::left("projects")
            .resizable(false)
            .exact_size(size.width)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(pal.ground)
                    .inner_margin(Margin::symmetric(MARGIN, 18)),
            )
            .show(ui, |ui| {
                self.settle_drag(ui, s);
                let shown = self.shown(s);
                let listed = selection::listed(s, &shown);
                self.list_header(ui, s, listed.len());
                ui.add_space(6.0);
                super::scroll::show(
                    ui,
                    ScrollArea::vertical()
                        .auto_shrink([false, true])
                        .max_height(ui.available_height() - 48.0),
                    |ui| {
                        self.find_place(ui, shown.len().saturating_sub(1));
                        // How many rows are drawn, the dragged one left out.
                        let mut place = 0;
                        for p in &shown {
                            let mark = changes_words::mark(s, p.id, &pal);
                            if self.view.selection.is_some() {
                                self.tick_row(ui, p.id, &p.name, mark.as_ref(), &listed);
                                continue;
                            }
                            if self.held(p.id) {
                                continue;
                            }
                            self.gap(ui, place);
                            let selected = self.view.selected == Some(p.id);
                            // Known by its project alone, not its place, so a
                            // drag and the keyboard hold on to it as it moves.
                            let known =
                                UiBuilder::new().scope_id(Id::unique(("project row", p.id)));
                            let r = ui.scope_builder(known, |ui| {
                                project_row(ui, &p.name, selected, mark.as_ref())
                            });
                            if r.inner.clicked() {
                                self.clicked(ui, p.id, &listed);
                            }
                            self.drag_row(ui, p.id, &r.inner, place);
                            self.move_keys(ui, s, p.id, &r.inner);
                            place += 1;
                        }
                        self.gap(ui, place);
                        self.remote_projects(ui, s, &listed);
                        self.drag_over(ui, s);
                    },
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    if ui.button("New project").clicked() {
                        self.start_new_project();
                    }
                });
            });
        let resizable = matches!(self.width_setting(s), ListWidth::Resizable(_));
        resizable.then(|| self.list_edge(ui, list.response.rect, size))
    }

    /// "Projects", the way to sort them, and the way into ticking several
    /// of them and back out.
    fn list_header(&mut self, ui: &mut Ui, s: &UiState, listed: usize) {
        let pal = Palette::of(ui.ctx());
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(
                RichText::new("Projects")
                    .font(FontId::new(15.0, semibold()))
                    .color(pal.muted()),
            );
            self.check_all_button(ui, s);
            rows::at_end(ui, "list header", 4.0, |ui| {
                ui.spacing_mut().item_spacing.x = links::gap(ui);
                if self.view.selection.is_some() {
                    let stop = widgets::quiet(ui, "Stop selecting", Some(pal.route))
                        .on_hover_text("Clear the ticks and show one project again.");
                    if stop.clicked() {
                        self.view.selection = None;
                    }
                    return;
                }
                if s.projects.len() > 1 {
                    self.sort_button(ui, s);
                }
                if listed > 1 {
                    let key = match Os::current() {
                        Os::MacOs => "Cmd",
                        Os::Windows | Os::Linux => "Ctrl",
                    };
                    let select =
                        widgets::quiet(ui, "Select", Some(pal.route)).on_hover_text(format!(
                            "Tick several projects to push, pull or sync them together. \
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
            self.view.follow = None;
        }
        if let Some(name) = &self.view.select_when_added
            && let Some(p) = s.projects.iter().rev().find(|p| &p.name == name)
        {
            self.view.selected = Some(p.id);
            self.view.select_when_added = None;
        }
        let valid = self.view.selected.is_some_and(|id| s.project(id).is_some());
        if !valid {
            self.view.selected = self.shown(s).first().map(|p| p.id);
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
    ) {
        let Some(sel) = &mut self.view.selection else {
            return;
        };
        let ticked = sel.ticked.contains(&id);
        if tick_button(ui, name, mark, ticked).clicked() {
            if ui.input(|i| i.modifiers.shift) {
                sel.extend(listed, id);
            } else {
                sel.toggle(id);
            }
        }
    }
}

/// A project's row with a box before its name, tinted like a selected row
/// while ticked. Screen readers hear a checkbox.
fn tick_button(ui: &mut Ui, name: &str, mark: Option<&Mark>, ticked: bool) -> egui::Response {
    let pal = Palette::of(ui.ctx());
    let fill = match ticked {
        true => pal.route_tint(),
        false => egui::Color32::TRANSPARENT,
    };
    let color = if ticked { pal.ink } else { pal.muted() };
    let width = ui.available_width();
    let tick = egui::IdSalt::new("tick");
    let mut atoms = Atoms::new((
        egui::Atom::custom(tick, Vec2::splat(TICK)),
        RichText::new(name).color(color),
        egui::Atom::grow(),
    ));
    if let Some(m) = mark {
        atoms.push_right(RichText::new(&m.text).small().color(m.color));
    }
    let laid = widgets::with_fill(ui, fill, |ui| {
        Button::new(atoms)
            .corner_radius(CornerRadius::same(CONTROL_RADIUS))
            .min_size(Vec2::new(width, 30.0))
            .wrap_mode(egui::TextWrapMode::Truncate)
            .atom_ui(ui)
    });
    if let Some(rect) = laid.rect(tick) {
        tick_mark::draw(ui, rect, TICK, ticked, pal.route, pal.muted());
    }
    let r = laid.response;
    let label = said(name, mark);
    r.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, ticked, &label));
    hover_text(r, name, mark)
}

/// What a row shows on hover: its name when the row cuts it short, and
/// what its mark means.
fn hover_text(r: egui::Response, name: &str, mark: Option<&Mark>) -> egui::Response {
    // A row is as wide as the list; only a cut name asks for more.
    let cut = r
        .intrinsic_size()
        .is_some_and(|s| s.x > r.rect.width() + 0.5);
    match (cut, mark) {
        (false, None) => r,
        (false, Some(m)) => r.on_hover_text(&m.said),
        (true, None) => r.on_hover_text(name),
        (true, Some(m)) => r.on_hover_ui(|ui| {
            ui.label(name);
            ui.label(&m.said);
        }),
    }
}

/// A row's name for screen readers, with what its mark means.
fn said(name: &str, mark: Option<&Mark>) -> String {
    match mark {
        Some(m) => format!("{name}. {}", m.said),
        None => name.to_string(),
    }
}

/// A project's row: clicked to show the project, dragged to move it.
fn project_row(ui: &mut Ui, name: &str, selected: bool, mark: Option<&Mark>) -> egui::Response {
    let pal = Palette::of(ui.ctx());
    let fill = if selected {
        pal.route_tint()
    } else {
        egui::Color32::TRANSPARENT
    };
    let color = if selected { pal.ink } else { pal.muted() };
    let width = ui.available_width();
    // The grow atom keeps the name on the left of a wide row, and the mark
    // on the right; a long name gives way to the mark.
    let mut atoms = Atoms::new((RichText::new(name).color(color), egui::Atom::grow()));
    if let Some(m) = mark {
        atoms.push_right(RichText::new(&m.text).small().color(m.color));
    }
    let r = widgets::with_fill(ui, fill, |ui| {
        ui.add(
            Button::new(atoms)
                .corner_radius(CornerRadius::same(CONTROL_RADIUS))
                .min_size(Vec2::new(width, 30.0))
                .wrap_mode(egui::TextWrapMode::Truncate)
                .sense(Sense::click_and_drag()),
        )
    });
    if mark.is_some() {
        let label = said(name, mark);
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
    }
    hover_text(r, name, mark)
}
