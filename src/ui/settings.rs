//! Settings: this computer's name, the Projects folder, the theme, updates,
//! checks for changes, the ignore list, the types of input, the log folder
//! and the control API.

use super::patterns;
use super::theme::Palette;
use super::tick_mark;
use super::tour::{self, Target};
use super::types_settings::{self, Types};
use super::widgets::{self, display_path};
use super::{App, Sheet, control_api, dialogs, links};
use crate::core::{Action, UiState};
use crate::ignore_rules::ProjectIgnores;
use crate::model::{ControlApi, ControlTransfers, InstanceSettings};
use egui::Ui;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Section {
    #[default]
    General,
    Ignores,
    Advanced,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub section: Section,
    /// The tabs shown since Settings opened: each starts at its top.
    pub shown: Vec<Section>,
    pub recovery: super::recovery::Draft,
    pub name: String,
    pub projects_folder: PathBuf,
    pub ignores: patterns::Editor,
    pub always_include: Vec<String>,
    pub removed_defaults: Vec<String>,
    pub new_include: String,
    /// Whether starred projects are checked for changes, and how many
    /// minutes apart.
    pub watch_on: bool,
    pub every_min: u32,
    /// Whether other programs on this computer can use the control API.
    pub control_api: bool,
    /// Whether the control API pushes and pulls projects for them.
    pub control_transfers: bool,
    pub remote_minutes: String,
    /// The types of input made here, and the one being edited.
    pub types: Types,
    /// Scroll to the control API's part once: Help opened Settings for it.
    pub reveal_control_api: bool,
    /// Whether paired computers may propose commands, and sounds are muted.
    pub proposals: super::proposal::settings::Choices,
    pub notifications: crate::notifications::Preferences,
    pub receive_notes: bool,
    /// Whether the window offers its tours.
    pub tours: bool,
}

impl From<&InstanceSettings> for Draft {
    fn from(s: &InstanceSettings) -> Draft {
        Draft {
            section: Section::General,
            shown: Vec::new(),
            recovery: s.recovery.into(),
            name: s.name.clone(),
            projects_folder: s.projects_folder.clone(),
            ignores: patterns::Editor {
                list: ProjectIgnores {
                    patterns: s.extra_ignores.clone(),
                    conditional: s.conditional_ignores.clone(),
                },
                ..Default::default()
            },
            always_include: s.always_include.clone(),
            removed_defaults: s.removed_default_ignores.clone(),
            new_include: String::new(),
            watch_on: s.watch.on,
            every_min: s.watch.every_min,
            control_api: s.control_api == ControlApi::On,
            control_transfers: s.control_transfers == ControlTransfers::On,
            remote_minutes: s.remote_timeout.minutes().to_string(),
            types: Types::of(&s.input_types),
            reveal_control_api: false,
            proposals: super::proposal::settings::Choices::of(s),
            notifications: s.notifications,
            receive_notes: !s.block_scratchpad,
            tours: !s.hide_tours,
        }
    }
}

impl Draft {
    /// The actions that turn `me` into this draft; nothing for unchanged parts.
    pub fn actions(&self, me: &InstanceSettings) -> Vec<Action> {
        let mut out = Vec::new();
        if let Some(prefs) = self.recovery.value()
            && prefs != me.recovery
        {
            out.push(Action::SetRecovery(prefs));
        }
        let name = self.name.trim();
        if !name.is_empty() && name != me.name {
            out.push(Action::Rename(name.to_string()));
        }
        if self.projects_folder != me.projects_folder {
            out.push(Action::SetProjectsFolder(self.projects_folder.clone()));
        }
        if self.ignores.list.patterns != me.extra_ignores
            || self.ignores.list.conditional != me.conditional_ignores
            || self.always_include != me.always_include
            || self.removed_defaults != me.removed_default_ignores
        {
            out.push(Action::SetIgnores {
                extra: self.ignores.list.patterns.clone(),
                conditional: self.ignores.list.conditional.clone(),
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
        if self.control_transfers != (me.control_transfers == ControlTransfers::On) {
            out.push(Action::SetControlTransfers(self.control_transfers));
        }
        if let Some(time) = control_api::timeout(&self.remote_minutes)
            && time != me.remote_timeout
        {
            out.push(Action::SetRemoteTimeout(time));
        }
        if self.types.list != me.input_types {
            out.push(Action::SetInputTypes(self.types.list.clone()));
        }
        out.extend(self.proposals.actions(me));
        if self.receive_notes == me.block_scratchpad {
            out.push(Action::SetReceiveNotes(self.receive_notes));
        }
        if self.tours == me.hide_tours {
            out.push(Action::SetTours(self.tours));
        }
        if self.notifications != me.notifications {
            out.push(Action::SetNotifications(self.notifications));
        }
        out
    }
}

impl App {
    pub(super) fn settings_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        if d.recovery.open {
            self.recovery_sheet(ui, s, &mut d.recovery);
            self.view.sheet = Sheet::Settings(d);
            return;
        }
        if d.reveal_control_api {
            d.section = Section::Advanced;
        }
        // A type's editor takes the place of Settings while it is open.
        if d.types.edit(ui) {
            self.view.sheet = Sheet::Settings(d);
            return;
        }
        // A type takes a while to get right, so the ones made or changed
        // here aren't lost to a stray click outside or Escape.
        let types_as_saved = d.types.list == s.me.input_types;
        let r = dialogs::sheet(ui, "settings", 640.0, types_as_saved, |ui| {
            dialogs::sheet_title(ui, "Settings");
            let tabs = super::arrows::row(ui, |ui| {
                for (tab, label) in [
                    (Section::General, "General"),
                    (Section::Ignores, "Ignore list"),
                    (Section::Advanced, "Advanced"),
                ] {
                    let button = super::marks::choice(ui, d.section == tab, label);
                    if button.clicked() {
                        button.request_focus();
                        d.section = tab;
                    }
                }
                ui.min_rect()
            });
            tour::mark_at(ui, Target::Tabs, tabs);
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);
            let first = !d.shown.contains(&d.section);
            d.shown.extend(first.then_some(d.section));
            ui.push_id(d.section, |ui| {
                dialogs::sheet_tab(ui, first, |ui| match d.section {
                    Section::General => self.settings_body(ui, s, &mut d),
                    Section::Ignores => super::ignore_settings::show(self, ui, s, &mut d),
                    Section::Advanced => self.advanced(ui, s, &mut d),
                })
            });
            if d.section != Section::Advanced
                && (control_api::timeout(&d.remote_minutes).is_none()
                    || d.recovery.value().is_none())
            {
                widgets::error_text(ui, "Check the highlighted fields in Advanced.");
            }
            if d.section != Section::Ignores && !d.ignores.can_save() {
                widgets::error_text(ui, "Finish or clear the pattern in Ignore list.");
            }
            let name_holds_up = super::settings_name::holds_up(&d.name, &s.me);
            if d.section != Section::General && name_holds_up {
                widgets::error_text(ui, "Check this computer's name in General.");
            }
            let fine = !name_holds_up
                && control_api::timeout(&d.remote_minutes).is_some()
                && d.recovery.value().is_some()
                && d.ignores.can_save();
            let offer = |ui: &mut Ui| {
                // Its steps are on this tab.
                if d.section == Section::General {
                    tour::offer_beside(ui, tour::Topic::Settings);
                }
            };
            let pair = dialogs::button_pair_beside(ui, "Save settings", false, fine, offer);
            tour::mark(ui, Target::Save, &pair[1]);
            dialogs::answer(pair)
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => self.view.sheet = Sheet::None,
            (_, Some(true)) => {
                d.ignores.add();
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
        super::settings_name::field(ui, &mut d.name);
        widgets::next_label(ui, "Address");
        let here = super::reach_text(&self.view.my_addresses, s.port, s.in_container);
        ui.label(super::preview_view::ticks(&here, pal.ink));
        let title = widgets::next_label(ui, "Projects folder").rect;
        let row = ui.horizontal_wrapped(|ui| {
            ui.label(widgets::mono(display_path(&d.projects_folder)).color(pal.ink));
            links::room(ui);
            if widgets::quiet(ui, "Choose folder", Some(pal.route)).clicked()
                && let Some(p) = self.pick_folder("Choose the Projects folder")
            {
                d.projects_folder = p;
            }
            ui.min_rect()
        });
        tour::mark_at(ui, Target::ProjectsFolder, title.union(row.inner));
        widgets::small_muted(
            ui,
            "Projects that arrive from another computer go here unless you choose a folder.",
        );

        self.appearance(ui, s);
        self.updates_section(ui, s);
        checks_section(ui, d);
        self.backup_section(ui, d, d.actions(&s.me).is_empty());
        super::proposal::settings::section(ui, &mut d.proposals);
        self.notification_settings(ui, &mut d.notifications, d.proposals.muted, s.me.sounds);
        widgets::next_section(ui, "Scratchpad");
        tick_mark::explained(
            ui,
            &mut d.receive_notes,
            "Let paired computers send scratchpad notes",
            "Notes stay in memory until cleared or you quit. Local programs with Control API access can read and edit them.",
        );
    }

    fn advanced(&mut self, ui: &mut Ui, s: &UiState, d: &mut Draft) {
        self.recovery_settings(ui, s, &mut d.recovery);
        control_api::remote_timeout(ui, &mut d.remote_minutes);
        types_settings::section(ui, &mut d.types, &s.me.input_types);

        widgets::next_section(ui, "Logs");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Open log folder").clicked() {
                self.act(Action::OpenLogFolder);
            }
            widgets::small_muted(
                ui,
                "Every connection, transfer and command run is logged there.",
            );
        });

        tour::setting(ui, &mut d.tours);

        // Last, under what more people change. Help scrolls here.
        let reveal = std::mem::take(&mut d.reveal_control_api);
        let (api, transfers) = (&mut d.control_api, &mut d.control_transfers);
        control_api::settings(ui, s, api, transfers, reveal);
    }
}

/// The intervals offered for checks for changes, in minutes.
const EVERY: [(u32, &str); 4] = [(5, "5 min"), (15, "15 min"), (30, "30 min"), (60, "1 hour")];

/// The part of Settings about checks for changes.
fn checks_section(ui: &mut Ui, d: &mut Draft) {
    widgets::next_section(ui, "Checks for changes");
    let on = tick_mark::checkbox(ui, &mut d.watch_on, "Check starred projects for changes");
    let often = ui.add_enabled_ui(d.watch_on, |ui| {
        super::arrows::row(ui, |ui| {
            widgets::muted(ui, "Every");
            for (minutes, label) in EVERY {
                if super::marks::choice(ui, d.every_min == minutes, label).clicked() {
                    d.every_min = minutes;
                }
            }
            ui.min_rect()
        })
    });
    tour::mark_at(ui, Target::Checks, on.rect.union(often.inner));
    widgets::small_muted(
        ui,
        "Star a project with ☆ at its top. Starred projects are compared with the computer \
         chosen at the top of the window, and the list marks each: ↓ for changes on that \
         computer, ↑ for changes on this one, ✓ when the two match. They are also checked when \
         this window comes forward and after each transfer.",
    );
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
