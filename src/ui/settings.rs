//! Settings: this computer's name, the Projects folder, the theme, updates,
//! checks for changes, the ignore list, the log folder and the control API.

use super::patterns::{self, pattern_list};
use super::theme::Palette;
use super::widgets::{self, display_path};
use super::{App, Sheet, control_api, dialogs, links};
use crate::core::{Action, UiState};
use crate::ignore_rules::DEFAULT_IGNORES;
use crate::model::{ControlApi, InstanceSettings};
use egui::{Grid, ScrollArea, TextEdit, Ui};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub name: String,
    pub projects_folder: PathBuf,
    pub extra: Vec<String>,
    pub always_include: Vec<String>,
    pub removed_defaults: Vec<String>,
    pub new_pattern: String,
    pub new_include: String,
    /// Whether starred projects are checked for changes, and how many
    /// minutes apart.
    pub watch_on: bool,
    pub every_min: u32,
    /// Whether other programs on this computer can use the control API.
    pub control_api: bool,
    /// Scroll to the control API's part once: Help opened Settings for it.
    pub reveal_control_api: bool,
}

impl From<&InstanceSettings> for Draft {
    fn from(s: &InstanceSettings) -> Draft {
        Draft {
            name: s.name.clone(),
            projects_folder: s.projects_folder.clone(),
            extra: s.extra_ignores.clone(),
            always_include: s.always_include.clone(),
            removed_defaults: s.removed_default_ignores.clone(),
            new_pattern: String::new(),
            new_include: String::new(),
            watch_on: s.watch.on,
            every_min: s.watch.every_min,
            control_api: s.control_api == ControlApi::On,
            reveal_control_api: false,
        }
    }
}

impl Draft {
    /// The actions that turn `me` into this draft; nothing for unchanged parts.
    pub fn actions(&self, me: &InstanceSettings) -> Vec<Action> {
        let mut out = Vec::new();
        let name = self.name.trim();
        if !name.is_empty() && name != me.name {
            out.push(Action::Rename(name.to_string()));
        }
        if self.projects_folder != me.projects_folder {
            out.push(Action::SetProjectsFolder(self.projects_folder.clone()));
        }
        if self.extra != me.extra_ignores
            || self.always_include != me.always_include
            || self.removed_defaults != me.removed_default_ignores
        {
            out.push(Action::SetIgnores {
                extra: self.extra.clone(),
                always_include: self.always_include.clone(),
                removed_defaults: self.removed_defaults.clone(),
            });
        }
        if self.watch_on != me.watch.on || self.every_min != me.watch.every_min {
            out.push(Action::SetWatch {
                on: self.watch_on,
                every_min: self.every_min,
            });
        }
        if self.control_api != (me.control_api == ControlApi::On) {
            out.push(Action::SetControlApi(self.control_api));
        }
        out
    }
}

impl App {
    pub(super) fn settings_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        let r = dialogs::sheet(ui, "settings", 640.0, true, |ui| {
            dialogs::sheet_title(ui, "Settings");
            ScrollArea::vertical()
                .max_height((ui.ctx().content_rect().height() - 230.0).max(240.0))
                .auto_shrink([false, true])
                .show(ui, |ui| self.settings_body(ui, s, &mut d));
            dialogs::button_row(ui, "Save settings", false, !d.name.trim().is_empty())
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => self.view.sheet = Sheet::None,
            (_, Some(true)) => {
                for a in d.actions(&s.me) {
                    self.act(a);
                }
                self.view.sheet = Sheet::None;
            }
            _ => {
                if matches!(self.view.sheet, Sheet::Settings(_)) {
                    self.view.sheet = Sheet::Settings(d);
                }
            }
        }
    }

    fn settings_body(&mut self, ui: &mut Ui, s: &UiState, d: &mut Draft) {
        let pal = Palette::of(ui.ctx());
        widgets::section(ui, "This computer");
        widgets::muted(ui, "Name");
        ui.add(TextEdit::singleline(&mut d.name).desired_width(320.0));
        widgets::small_muted(ui, "Other computers see this name.");
        ui.add_space(6.0);
        widgets::muted(ui, "Address");
        let here = super::reach_text(&self.view.my_addresses, s.port, s.in_container);
        ui.label(super::preview_view::ticks(&here, pal.ink));
        ui.add_space(10.0);
        widgets::muted(ui, "Projects folder");
        ui.horizontal(|ui| {
            ui.label(widgets::mono(display_path(&d.projects_folder)).color(pal.ink));
            links::room(ui);
            if widgets::quiet(ui, "Choose folder", Some(pal.route)).clicked()
                && let Some(p) = self.pick_folder("Choose the Projects folder")
            {
                d.projects_folder = p;
            }
        });
        widgets::small_muted(
            ui,
            "Projects that arrive from another computer go here unless you choose a folder.",
        );

        ui.add_space(16.0);
        self.appearance(ui, s);

        self.updates_section(ui, s);
        checks_section(ui, d);

        ui.add_space(16.0);
        widgets::section(ui, "Ignore list");
        widgets::small_muted(
            ui,
            "Files and folders that match a ticked or listed pattern are left out of the \
             transfers this computer starts, on both computers. Changes apply to the next \
             transfer.",
        );
        ui.add_space(4.0);
        Grid::new("defaults")
            .num_columns(4)
            .spacing([24.0, 4.0])
            .show(ui, |ui| {
                // The transfer's own temp files are always skipped; not a choice.
                let shown = DEFAULT_IGNORES.iter().filter(|p| !p.ends_with(".pt-tmp"));
                for (i, pat) in shown.enumerate() {
                    let mut on = !d.removed_defaults.iter().any(|r| r == pat);
                    if ui.checkbox(&mut on, widgets::mono(*pat)).changed() {
                        if on {
                            d.removed_defaults.retain(|r| r != pat);
                        } else {
                            d.removed_defaults.push(pat.to_string());
                        }
                    }
                    if i % 4 == 3 {
                        ui.end_row();
                    }
                }
            });
        let folders: Vec<&str> = s
            .projects
            .iter()
            .flat_map(|p| p.folders.iter().map(|f| f.name.as_str()))
            .collect();
        ui.add_space(8.0);
        pattern_list(
            ui,
            "Your patterns",
            &mut d.extra,
            &mut d.new_pattern,
            ("New pattern", "*.log"),
            "Add pattern",
            &folders,
        );
        ui.add_space(4.0);
        patterns::help(ui);
        widgets::small_muted(
            ui,
            "You can also ignore files straight from a transfer's preview.",
        );
        ui.add_space(8.0);
        pattern_list(
            ui,
            "Always include",
            &mut d.always_include,
            &mut d.new_include,
            ("New always include pattern", ".env.example"),
            "Add to always include",
            &folders,
        );
        widgets::small_muted(
            ui,
            "Always include wins over every ignore pattern, except inside a folder that is \
             left out.",
        );

        ui.add_space(16.0);
        widgets::section(ui, "Logs");
        ui.horizontal(|ui| {
            if ui.button("Open log folder").clicked() {
                self.act(Action::OpenLogFolder);
            }
            widgets::small_muted(
                ui,
                "Every connection, transfer and command run is logged there.",
            );
        });

        // Last, under what more people change. Help scrolls here.
        let reveal = std::mem::take(&mut d.reveal_control_api);
        control_api::settings(ui, s, &mut d.control_api, reveal);
    }
}

/// The intervals offered for checks for changes, in minutes.
const EVERY: [(u32, &str); 4] = [(5, "5 min"), (15, "15 min"), (30, "30 min"), (60, "1 hour")];

/// The part of Settings about checks for changes.
fn checks_section(ui: &mut Ui, d: &mut Draft) {
    ui.add_space(16.0);
    widgets::section(ui, "Checks for changes");
    ui.checkbox(&mut d.watch_on, "Check starred projects for changes");
    ui.add_enabled_ui(d.watch_on, |ui| {
        ui.horizontal(|ui| {
            widgets::muted(ui, "Every");
            for (minutes, label) in EVERY {
                if ui.selectable_label(d.every_min == minutes, label).clicked() {
                    d.every_min = minutes;
                }
            }
        });
    });
    widgets::small_muted(
        ui,
        "Star a project with ☆ at its top. Starred projects are compared with the computer \
         chosen at the top of the window, and the list marks each: ↓ for changes on that \
         computer, ↑ for changes on this one, ✓ when the two match. They are also checked when \
         this window comes forward and after each transfer.",
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ThemeChoice;

    fn me() -> InstanceSettings {
        InstanceSettings {
            id: uuid::Uuid::nil(),
            name: "Studio".into(),
            projects_folder: "/dev".into(),
            extra_ignores: vec![],
            always_include: vec![],
            removed_default_ignores: vec![],
            last_peer: None,
            theme: ThemeChoice::Dark,
            port: 0,
            last_started: None,
            project_sort: Default::default(),
            project_order: Vec::new(),
            watch: Default::default(),
            list_width: Default::default(),
            control_api: Default::default(),
        }
    }

    #[test]
    fn an_unchanged_draft_sends_nothing() {
        assert!(Draft::from(&me()).actions(&me()).is_empty());
    }

    #[test]
    fn only_changed_parts_are_sent() {
        let mut d = Draft::from(&me());
        d.name = "  Desk  ".into();
        d.extra.push("*.log".into());
        let a = d.actions(&me());
        assert_eq!(a[0], Action::Rename("Desk".into()));
        assert!(matches!(a[1], Action::SetIgnores { .. }));
        assert_eq!(a.len(), 2);
    }
}
