//! Recovery is an immediate action on this computer. Keep the Settings
//! draft while browsing, and confirm clearing separately from saving it.
use super::{App, command_fields, dialogs, rows, said, tick_mark, widgets};
use crate::core::{Action, UiState};
use crate::recovery::{Listing, Preferences, Version};
use crate::units::{count, size};
use egui::{TextEdit, Ui};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub open: bool,
    enabled: bool,
    limit: String,
    query: String,
    enter: super::first_result::Enter,
    page: usize,
    clearing: bool,
}

impl From<Preferences> for Draft {
    fn from(p: Preferences) -> Self {
        Self {
            enabled: p.enabled,
            limit: p.limit_mb.to_string(),
            ..Default::default()
        }
    }
}

impl Draft {
    pub(super) fn value(&self) -> Option<Preferences> {
        let limit_mb = self.limit.trim().parse().ok()?;
        (limit_mb > 0).then_some(Preferences {
            enabled: self.enabled,
            limit_mb,
        })
    }
}

impl App {
    pub(super) fn recovery_settings(&self, ui: &mut Ui, s: &UiState, d: &mut Draft) {
        widgets::section(ui, "File recovery");
        tick_mark::checkbox(
            ui,
            &mut d.enabled,
            "Keep files that transfers replace or delete here",
        );
        widgets::small_muted(
            ui,
            "Includes incoming pushes and automatic transfers. Copies stay on this computer. Turning this off keeps existing history.",
        );
        ui.add_space(6.0);
        let r = ui
            .horizontal_wrapped(|ui| {
                widgets::muted(ui, "Size limit");
                let r = widgets::field(ui, TextEdit::singleline(&mut d.limit).desired_width(82.0));
                command_fields::named(&r, "Size limit in MB", &d.limit);
                ui.label("MB");
                if let Some(p) = d.value()
                    && p.limit_mb >= 1000
                {
                    widgets::muted(ui, format!("({:.2} GB)", f64::from(p.limit_mb) / 1000.0));
                }
                r
            })
            .inner;
        match d.value() {
            None => {
                let error = widgets::error_text(ui, "Enter a whole number of at least 1 MB.");
                said::error_of(ui, &r, &error);
            }
            Some(p) if p.limit_mb < s.me.recovery.limit_mb => {
                widgets::small_muted(
                    ui,
                    "Saving this smaller limit may permanently remove the oldest copies.",
                );
            }
            _ => {}
        }
        widgets::small_muted(
            ui,
            "Oldest copies go first. Files larger than the limit, temporary files and symbolic links are skipped.",
        );
        ui.add_space(6.0);
        if ui.button("Recovery history…").clicked() {
            d.open = true;
            self.act(Action::ShowRecovery);
        }
    }

    pub(super) fn recovery_sheet(&self, ui: &Ui, s: &UiState, d: &mut Draft) {
        if d.clearing {
            let r = dialogs::sheet(ui, "clear recovery", dialogs::CONFIRM_WIDTH, true, |ui| {
                dialogs::sheet_title(ui, "Clear recovery history?");
                ui.label("Permanently delete all recovery copies on this computer. Project files and configuration backups stay as they are.");
                dialogs::button_row(ui, "Clear history", true, !s.recovery_busy)
            });
            if !r.dismissed && r.inner == Some(true) {
                self.act(Action::ClearRecovery);
                d.query.clear();
                d.page = 0;
            }
            if r.dismissed || r.inner.is_some() {
                d.clearing = false;
            }
            return;
        }
        let r = dialogs::sheet(ui, "recovery history", 680.0, true, |ui| {
            dialogs::sheet_title(ui, "Recovery history");
            dialogs::sheet_body(ui, |ui| {
                let used = s.recovery.as_deref().map_or(0, |l| l.used);
                let budget = u64::from(s.me.recovery.limit_mb) * 1_000_000;
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!(
                        "{} used of {} MB",
                        size(used),
                        count(s.me.recovery.limit_mb as usize)
                    ));
                    if ui
                        .add_enabled(!s.recovery_busy, egui::Button::new("Refresh"))
                        .clicked()
                    {
                        self.act(Action::ShowRecovery);
                    }
                    if ui
                        .add_enabled(
                            !s.recovery_busy
                                && (used > 0 || matches!(s.recovery_note, Some(Err(_)))),
                            egui::Button::new("Clear recovery history…"),
                        )
                        .clicked()
                    {
                        d.clearing = true;
                    }
                });
                if budget > 0 {
                    let bar = ui.add(
                        egui::ProgressBar::new((used as f32 / budget as f32).min(1.0))
                            .desired_height(5.0),
                    );
                    said::progress(ui, &bar, "Recovery space used");
                }
                if s.recovery_busy {
                    widgets::muted(ui, "Updating recovery history…");
                } else if let Some(note) = &s.recovery_note {
                    match note {
                        Ok(text) => {
                            ui.label(text);
                        }
                        Err(why) => {
                            widgets::error_text(ui, why);
                        }
                    }
                }
                if let Some(list) = s.recovery.as_deref() {
                    ui.add_enabled_ui(!s.recovery_busy, |ui| self.list_versions(ui, s, d, list));
                }
            });
            ui.add_space(12.0);
            dialogs::right_row(ui, |ui| ui.button("Back to settings").clicked()).inner
        });
        if r.dismissed || r.inner {
            d.open = false;
        }
    }

    fn list_versions(&self, ui: &mut Ui, s: &UiState, d: &mut Draft, list: &Listing) {
        if list.skipped > 0 {
            widgets::small_muted(
                ui,
                format!(
                    "{} skipped this session because of the size limit or an unsupported name.",
                    widgets::plural(list.skipped, "file", "files")
                ),
            );
        }
        if list.versions.is_empty() {
            ui.add_space(10.0);
            widgets::muted(ui, "No recovery copies on this computer.");
            return;
        }
        ui.add_space(8.0);
        widgets::small_muted(
            ui,
            "Restore saves to the original folder. If the name is taken, the restored file gets a new name. Save copy lets you choose another folder.",
        );
        ui.add_space(6.0);
        let r = widgets::field(
            ui,
            TextEdit::singleline(&mut d.query)
                .hint_text("Search by file or project")
                .desired_width(f32::INFINITY),
        );
        command_fields::named(&r, "Search recovery history", &d.query);
        d.enter.field(ui, &r);
        if r.changed() {
            d.page = 0;
        }
        const PAGE: usize = 25;
        let needle = d.query.to_lowercase();
        let mut records = list
            .versions
            .iter()
            .filter(|v| {
                needle.is_empty()
                    || v.rel.to_lowercase().contains(&needle)
                    || v.project.to_lowercase().contains(&needle)
            })
            .skip(d.page * PAGE)
            .peekable();
        if records.peek().is_none() {
            widgets::muted(ui, "No matching files.");
        }
        let found = d.enter.results(ui);
        for v in records.by_ref().take(PAGE) {
            ui.add_space(4.0);
            ui.separator();
            self.version(ui, s, v);
        }
        d.enter.lead(ui, found, true);
        if d.page > 0 || records.peek().is_some() {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(d.page > 0, egui::Button::new("Newer versions"))
                    .clicked()
                {
                    d.page -= 1;
                }
                if ui
                    .add_enabled(
                        records.peek().is_some(),
                        egui::Button::new("Older versions"),
                    )
                    .clicked()
                {
                    d.page += 1;
                }
            });
        }
    }

    fn version(&self, ui: &mut Ui, s: &UiState, v: &Version) {
        let reason = if v.removed { "Deleted" } else { "Replaced" };
        let date = super::history::date_time(v.saved_ms);
        let label = format!("{} · {reason} · {date} · {}", v.project, size(v.size));
        let here = s.projects.iter().any(|p| {
            p.folders
                .iter()
                .any(|f| f.local_path.as_ref() == Some(&v.root))
        });
        rows::Ends::new(ui, ("version", v.id)).least(180.).show(
            ui,
            |ui| {
                ui.add(egui::Label::new(widgets::mono(&v.rel)).wrap());
            },
            |ui| {
                let restore = ui.add_enabled(here, egui::Button::new("Restore"));
                if said::named(restore, &format!("Restore {} from {date}", v.rel)).clicked() {
                    self.act(Action::RecoverFile(v.id, None));
                }
                if said::named(
                    ui.button("Save copy…"),
                    &format!("Save copy… of {} from {date}", v.rel),
                )
                .clicked()
                    && let Some(dir) = self.pick_folder("Save a recovery copy in this folder")
                {
                    self.act(Action::RecoverFile(v.id, Some(dir)));
                }
            },
        );
        widgets::small_muted(ui, label);
        widgets::small_muted(
            ui,
            if here {
                widgets::display_path(&v.root)
            } else {
                "Original project folder unavailable. Use Save copy.".into()
            },
        );
    }
}
