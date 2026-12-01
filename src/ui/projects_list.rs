//! The left column: every project, the way to add one, and boxes to tick
//! several to transfer together.

use super::selection::{self, Selection};
use super::theme::{CONTROL_RADIUS, Palette, semibold};
use super::widgets::{self, display_path};
use super::{App, Sheet, dialogs};
use crate::core::{Action, UiState};
use crate::model::{Os, ProjectId};
use egui::{
    Align, Button, CornerRadius, FontId, Frame, Layout, Margin, Panel, RichText, ScrollArea,
    Stroke, Ui, Vec2, WidgetInfo, WidgetType,
};
use std::path::PathBuf;

impl App {
    pub(super) fn projects_list(&mut self, ui: &mut Ui, s: &UiState) {
        let pal = Palette::of(ui.ctx());
        Panel::left("projects")
            .resizable(false)
            .exact_size(230.0)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(pal.ground)
                    .inner_margin(Margin::symmetric(12, 18)),
            )
            .show(ui, |ui| {
                let listed = selection::listed(s);
                self.list_header(ui, listed.len());
                ui.add_space(6.0);
                ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .max_height(ui.available_height() - 48.0)
                    .show(ui, |ui| {
                        for p in &s.projects {
                            if self.view.selection.is_some() {
                                self.tick_row(ui, p.id, &p.name, &listed);
                            } else {
                                let selected = self.view.selected == Some(p.id);
                                if project_row(ui, &p.name, selected).clicked() {
                                    self.clicked(ui, p.id, &listed);
                                }
                            }
                        }
                        self.remote_projects(ui, s, &listed);
                    });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    if ui.button("New project").clicked() {
                        self.start_new_project();
                    }
                });
            });
    }

    /// "Projects", and the way into ticking several of them and back out.
    fn list_header(&mut self, ui: &mut Ui, listed: usize) {
        let pal = Palette::of(ui.ctx());
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(
                RichText::new("Projects")
                    .font(FontId::new(15.0, semibold()))
                    .color(pal.muted()),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(4.0);
                if self.view.selection.is_some() {
                    let stop = widgets::quiet(ui, "Stop selecting", Some(pal.route))
                        .on_hover_text("Clear the ticks and show one project again.");
                    if stop.clicked() {
                        self.view.selection = None;
                    }
                } else if listed > 1 {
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
        listed: &[ProjectId],
    ) {
        let Some(sel) = &mut self.view.selection else {
            return;
        };
        let ticked = sel.ticked.contains(&id);
        if tick_button(ui, name, ticked).clicked() {
            if ui.input(|i| i.modifiers.shift) {
                sel.extend(listed, id);
            } else {
                sel.toggle(id);
            }
        }
    }

    pub(super) fn start_new_project(&mut self) {
        if let Some(folder) = self.pick_folder("Choose the project's folder") {
            let name = folder_name(&folder);
            self.view.sheet = Sheet::NewProject { name, folder };
        }
    }

    pub(super) fn new_project_sheet(&mut self, ui: &mut Ui, mut name: String, mut folder: PathBuf) {
        let r = dialogs::sheet(ui, "new_project", 460.0, true, |ui| {
            dialogs::sheet_title(ui, "New project");
            widgets::muted(ui, "Folder on this computer");
            ui.horizontal(|ui| {
                ui.label(widgets::mono(display_path(&folder)));
            });
            if widgets::quiet(ui, "Choose another folder", None).clicked()
                && let Some(f) = self.pick_folder("Choose the project's folder")
            {
                if name == folder_name(&folder) {
                    name = folder_name(&f);
                }
                folder = f;
            }
            ui.add_space(10.0);
            widgets::muted(ui, "Name");
            let edit = ui.add(egui::TextEdit::singleline(&mut name).desired_width(f32::INFINITY));
            if edit.gained_focus() || !edit.has_focus() && ui.memory(|m| m.focused().is_none()) {
                edit.request_focus();
            }
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            widgets::small_muted(
                ui,
                "Other computers get this name too. You can add more folders later.",
            );
            let problem = name_problem(&name, &folder);
            if let Some(why) = &problem {
                widgets::error_text(ui, why);
            }
            let ok = problem.is_none() && !name.trim().is_empty();
            match dialogs::button_row(ui, "Create project", false, ok) {
                Some(answer) => Some(answer),
                None if enter && ok => Some(true),
                None => None,
            }
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => self.view.sheet = Sheet::None,
            (_, Some(true)) => {
                self.act(Action::CreateProject {
                    name: name.trim().to_string(),
                    folder,
                });
                self.view.sheet = Sheet::None;
                // Shown once added, which needs the panel back.
                self.view.selection = None;
                self.view.select_when_added = Some(name.trim().to_string());
            }
            _ => self.view.sheet = Sheet::NewProject { name, folder },
        }
    }
}

/// Why the project can't be created as entered, for an inline error. Any
/// name will do; a blank one only disables the button, so only the folder's
/// name, which other computers use as a folder name, is checked.
fn name_problem(name: &str, folder: &std::path::Path) -> Option<String> {
    if name.trim().is_empty() {
        return None;
    }
    crate::naming::name_problem("Folder", &folder_name(folder))
        .map(|why| format!("{why} Rename the folder on disk or choose another one."))
}

fn folder_name(p: &std::path::Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// A project's row with a box before its name, tinted like a selected row
/// while ticked. Screen readers hear a checkbox.
fn tick_button(ui: &mut Ui, name: &str, ticked: bool) -> egui::Response {
    let pal = Palette::of(ui.ctx());
    let fill = match ticked {
        true => pal.route_tint(),
        false => egui::Color32::TRANSPARENT,
    };
    let color = if ticked { pal.ink } else { pal.muted() };
    let width = ui.available_width();
    let mark = egui::Id::new("tick");
    let laid = widgets::with_fill(ui, fill, |ui| {
        Button::new((
            egui::Atom::custom(mark, Vec2::splat(14.0)),
            RichText::new(name).color(color),
            egui::Atom::grow(),
        ))
        .corner_radius(CornerRadius::same(CONTROL_RADIUS))
        .min_size(Vec2::new(width, 30.0))
        .wrap_mode(egui::TextWrapMode::Truncate)
        .atom_ui(ui)
    });
    if let Some(rect) = laid.rect(mark) {
        tick_box(ui, rect, ticked);
    }
    let r = laid.response;
    let name = name.to_string();
    r.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, ticked, &name));
    r
}

/// The box of a row that can be ticked, drawn centred in `rect`: filled
/// with a check mark while ticked, an outline while not.
fn tick_box(ui: &Ui, rect: egui::Rect, ticked: bool) {
    let pal = Palette::of(ui.ctx());
    let r = egui::Rect::from_center_size(rect.center(), Vec2::splat(14.0));
    let p = ui.painter();
    let corner = CornerRadius::same(3);
    if !ticked {
        let stroke = Stroke::new(1.2, pal.muted());
        p.rect_stroke(r, corner, stroke, egui::StrokeKind::Inside);
        return;
    }
    p.rect_filled(r, corner, pal.route);
    let at = |x: f32, y: f32| r.min + Vec2::new(x, y);
    let mark = vec![at(3.5, 7.3), at(6.0, 9.8), at(10.6, 4.4)];
    p.add(egui::Shape::line(mark, Stroke::new(1.8, pal.on_fill())));
}

fn project_row(ui: &mut Ui, name: &str, selected: bool) -> egui::Response {
    let pal = Palette::of(ui.ctx());
    let fill = if selected {
        pal.route_tint()
    } else {
        egui::Color32::TRANSPARENT
    };
    let color = if selected { pal.ink } else { pal.muted() };
    let width = ui.available_width();
    widgets::with_fill(ui, fill, |ui| {
        ui.add(
            // The trailing grow atom keeps the name on the left of a wide row.
            Button::new((RichText::new(name).color(color), egui::Atom::grow()))
                .corner_radius(CornerRadius::same(CONTROL_RADIUS))
                .min_size(Vec2::new(width, 30.0))
                .wrap_mode(egui::TextWrapMode::Truncate),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::name_problem;
    use std::path::Path;

    #[test]
    fn a_trailing_space_while_typing_a_project_name_is_no_problem() {
        let folder = Path::new("/work/app");
        assert_eq!(name_problem("My ", folder), None);
        assert_eq!(name_problem("What Next?", folder), None);
        // The folder name is used as it is on disk.
        assert!(name_problem("My", Path::new("/work/app ")).is_some());
    }
}
