//! What each tab of Settings shows, all of it or those settings that a
//! search found.

use super::super::proposal::settings as choices;
use super::super::theme::Palette;
use super::super::tour::{self, Target};
use super::super::widgets::{self, display_path};
use super::super::{App, arrows, control_api, ignore_settings, links, marks, preview_view, said};
use super::super::{reach_text, settings_name, tick_mark, types_settings};
use super::{Draft, Item, Section, section};
use crate::core::{Action, UiState};
use egui::Ui;

impl App {
    /// What the search found, each setting as its own tab shows it, under
    /// the name of that tab.
    pub(super) fn found(&mut self, ui: &mut Ui, s: &UiState, d: &mut Draft, view: &[Item]) {
        for tab in Section::ALL {
            let here = view.iter().filter(|item| item.tab() == tab).count();
            if here == 0 {
                continue;
            }
            if ui.min_rect().height() > 0.0 {
                ignore_settings::separate(ui);
            }
            let matches = widgets::plural(here as u64, "match", "matches");
            let r = widgets::small_muted(ui, format!("{matches} in {}", tab.label()));
            said::polite(ui, &r);
            ui.add_space(4.0);
            ui.push_id(tab, |ui| self.tab(ui, s, d, tab, view));
        }
        if view.is_empty() {
            let none = "No matching settings. Try another word or clear the search.";
            let r = widgets::muted(ui, none);
            said::polite(ui, &r);
        }
    }

    /// Those settings of `tab` that are in `view`.
    pub(super) fn tab(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        d: &mut Draft,
        tab: Section,
        view: &[Item],
    ) {
        match tab {
            Section::General => self.general(ui, s, d, view),
            Section::Ignores => ignore_settings::show(self, ui, s, d, view),
            Section::Advanced => self.advanced(ui, s, d, view),
        }
    }

    fn general(&mut self, ui: &mut Ui, s: &UiState, d: &mut Draft, view: &[Item]) {
        let shows = |item| view.contains(&item);
        self.this_computer(ui, s, d, view);
        self.appearance(ui, s, view);
        if shows(Item::Updates) {
            self.updates_section(ui, s);
        }
        if shows(Item::Checks) {
            checks_section(ui, d);
        }
        if shows(Item::Backup) {
            self.backup_section(ui, d, d.actions(&s.me).is_empty());
        }
        if shows(Item::Proposals) {
            choices::proposals(ui, &mut d.proposals.take);
        }
        if shows(Item::Sounds) {
            choices::sounds(ui, &mut d.proposals);
        }
        if shows(Item::Notifications) {
            self.notification_settings(ui, &mut d.notifications, d.proposals.muted, s.me.sounds);
        }
        if shows(Item::Scratchpad) {
            section(ui, "Scratchpad");
            tick_mark::explained(
                ui,
                &mut d.receive_notes,
                "Let paired computers send scratchpad notes",
                "Notes stay in memory until cleared or you quit. A computer can replace the notes it sent, and each note keeps its earlier versions. Local programs with Control API access can read and edit them.",
            );
        }
    }

    fn this_computer(&mut self, ui: &mut Ui, s: &UiState, d: &mut Draft, view: &[Item]) {
        let shown = [Item::Name, Item::Address, Item::ProjectsFolder].map(|i| view.contains(&i));
        let [name, address, folder] = shown;
        if !shown.contains(&true) {
            return;
        }
        let label = |ui: &mut Ui, text: &str, under_another: bool| match under_another {
            true => widgets::next_label(ui, text),
            false => widgets::muted(ui, text),
        };
        let pal = Palette::of(ui.ctx());
        section(ui, "This computer");
        if name {
            settings_name::field(ui, &mut d.name);
        }
        if address {
            label(ui, "Address", name);
            let here = reach_text(&self.view.my_addresses, s.port, s.in_container);
            ui.label(preview_view::ticks(&here, pal.ink));
        }
        if !folder {
            return;
        }
        let title = label(ui, "Projects folder", name || address).rect;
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
    }

    fn advanced(&mut self, ui: &mut Ui, s: &UiState, d: &mut Draft, view: &[Item]) {
        let shows = |item| view.contains(&item);
        if shows(Item::Recovery) {
            self.recovery_settings(ui, s, &mut d.recovery);
        }
        if shows(Item::Timeout) {
            control_api::remote_timeout(ui, &mut d.remote_minutes);
        }
        if shows(Item::Secrets) {
            self.secrets_section(ui, s);
        }
        if shows(Item::Types) {
            types_settings::section(ui, &mut d.types, &s.me.input_types);
        }
        if shows(Item::Logs) {
            section(ui, "Logs");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Open log folder").clicked() {
                    self.act(Action::OpenLogFolder);
                }
                widgets::small_muted(
                    ui,
                    "Every connection, transfer and command run is logged there.",
                );
            });
        }
        if shows(Item::Tours) {
            tour::setting(ui, &mut d.tours);
        }
        // Last, under what more people change. Help scrolls here.
        if shows(Item::ControlApi) {
            let reveal = std::mem::take(&mut d.reveal_control_api);
            let (api, transfers) = (&mut d.control_api, &mut d.control_transfers);
            control_api::settings(ui, s, api, transfers, reveal);
        }
    }
}

/// The intervals offered for checks for changes, in minutes.
const EVERY: [(u32, &str); 4] = [(5, "5 min"), (15, "15 min"), (30, "30 min"), (60, "1 hour")];

/// The part of Settings about checks for changes.
fn checks_section(ui: &mut Ui, d: &mut Draft) {
    section(ui, "Checks for changes");
    let on = tick_mark::checkbox(ui, &mut d.watch_on, "Check projects for changes");
    let often = ui.add_enabled_ui(d.watch_on, |ui| {
        arrows::row(ui, |ui| {
            widgets::muted(ui, "Every");
            for (minutes, label) in EVERY {
                if marks::choice(ui, d.every_min == minutes, label).clicked() {
                    d.every_min = minutes;
                }
            }
            ui.min_rect()
        })
    });
    tour::mark_at(ui, Target::Checks, on.rect.union(often.inner));
    ui.add_enabled_ui(d.watch_on, |ui| {
        arrows::row(ui, |ui| {
            for (group, label) in [
                (true, "Every project in the group you show"),
                (false, "Starred projects only"),
            ] {
                if marks::choice(ui, d.watch_group == group, label).clicked() {
                    d.watch_group = group;
                }
            }
        })
    });
    widgets::small_muted(
        ui,
        "Projects are compared with the computer chosen at the top of the window: → means \
         changes to push from this computer, ← changes to pull from that one, ✓ that the two \
         match. They are also checked when this window comes forward and after each transfer. A \
         project with a star (☆ at its top) is checked whichever group you show.",
    );
}
