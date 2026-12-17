//! One local file picker and confirmation for Settings and command rows.
use super::theme::Palette;
use super::{App, Confirm, Sheet, command_fields, dialogs, links, rows, said, tick_mark, widgets};
use crate::backup::Operation;
use crate::core::Action;
use crate::model::{Command, CommandId, Project, ProjectId};
use egui::{TextEdit, Ui};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    op: Operation,
    pub file: String,
    settings: bool,
    confirmed: bool,
    from_settings: Option<Box<super::settings::Draft>>,
    command: Option<(ProjectId, CommandId)>,
}

impl Draft {
    pub fn new(op: Operation) -> Self {
        Self {
            op,
            file: String::new(),
            settings: true,
            confirmed: false,
            from_settings: None,
            command: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub project: ProjectId,
    pub command: CommandId,
    pub op: Operation,
    pub description: String,
}

impl App {
    pub(super) fn backup_section(
        &mut self,
        ui: &mut Ui,
        settings: &super::settings::Draft,
        saved: bool,
    ) {
        ui.add_space(16.0);
        widgets::section(ui, "Backup and restore");
        widgets::small_muted(
            ui,
            "All saved projects, commands, groups and global settings on this computer.",
        );
        if saved {
            // The note comes and goes with each change to Settings. It takes
            // one ID either way, as a scope does: without that, all that
            // follows it would go by other IDs after each change, and the
            // keyboard would lose its place in the field being typed in.
            ui.skip_ahead_auto_ids(1);
        } else {
            ui.scope(|ui| {
                widgets::small_muted(
                    ui,
                    "Save or cancel your changes to Settings before backing up or restoring.",
                );
            });
        }
        ui.horizontal(|ui| {
            for op in [Operation::Backup, Operation::Restore] {
                let label = if op == Operation::Backup {
                    "Back up configuration"
                } else {
                    "Restore configuration"
                };
                if ui.add_enabled(saved, egui::Button::new(label)).clicked() {
                    let mut draft = Draft::new(op);
                    draft.from_settings = Some(Box::new(settings.clone()));
                    self.view.sheet = Sheet::Configuration(draft);
                }
            }
        });
    }

    pub(super) fn configuration_row(
        &mut self,
        s: &crate::core::UiState,
        ui: &mut Ui,
        p: &Project,
        c: &Command,
        op: Operation,
    ) {
        let pal = Palette::of(ui.ctx());
        let (run, (edit, delete)) = rows::Ends::new(ui, ("command", c.id))
            .truncate()
            .spacing(links::gap(ui))
            .command(
                ui,
                |ui| {
                    let run = said::named(
                        ui.button(format!("▶ {}", op.label())),
                        &format!("Run {}", op.label()),
                    )
                    .clicked();
                    super::tips::row_badge(ui, "Built in", op.label(), op.description());
                    widgets::muted(ui, "All projects");
                    run
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = links::gap(ui);
                    self.history_button(
                        ui,
                        s,
                        p.id,
                        crate::model::groups::Row::Here(c.id),
                        op.label(),
                        false,
                    );
                    let edit = said::named(
                        widgets::quiet(ui, "Edit", None),
                        &format!("Edit {}", op.label()),
                    )
                    .clicked();
                    let delete = said::named(
                        widgets::quiet(ui, "Delete", Some(pal.removed)),
                        &format!("Delete {}", op.label()),
                    )
                    .clicked();
                    (edit, delete)
                },
            );
        widgets::small_muted(
            ui,
            if c.description.is_empty() {
                op.description()
            } else {
                &c.description
            },
        );
        if run {
            self.view.sheet = Sheet::Configuration(Draft {
                command: Some((p.id, c.id)),
                ..Draft::new(op)
            });
        }
        if edit {
            self.view.sheet = Sheet::EditConfiguration(Edit {
                project: p.id,
                command: c.id,
                op,
                description: c.description.clone(),
            });
        }
        if delete {
            self.view.confirm = Some(Confirm::DeleteCommand(p.id, c.id));
        }
    }

    pub(super) fn edit_configuration(&mut self, ui: &mut Ui, mut d: Edit) {
        let r = dialogs::sheet(ui, "edit configuration command", 500., true, |ui| {
            dialogs::sheet_title(ui, &format!("Edit {}", d.op.label()));
            dialogs::sheet_body(ui, |ui| description(ui, d.op, &mut d.description));
            dialogs::button_row(ui, "Save description", false, true)
        });
        self.view.sheet = match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => Sheet::None,
            (_, Some(true)) => {
                self.act(Action::ConfigurationCommand(
                    d.project,
                    Some(d.command),
                    d.op,
                    d.description,
                ));
                Sheet::None
            }
            _ => Sheet::EditConfiguration(d),
        }
    }

    pub(super) fn configuration_sheet(&mut self, ui: &mut Ui, mut d: Draft) {
        let restore = d.op == Operation::Restore;
        let title = if restore {
            "Restore configuration"
        } else {
            "Back up configuration"
        };
        let r = dialogs::sheet(ui, "configuration file", 540., true, |ui| {
            dialogs::sheet_title(ui, title);
            dialogs::sheet_body(ui, |ui| {
                widgets::section(ui, "All projects on this computer");
                ui.label("Includes folder locations, project descriptions, project ignores, scripts, chains, shared commands and command groups.");
                widgets::small_muted(
                    ui,
                    "Project files, pairing keys, logs and API tokens stay on this computer.",
                );
                ui.add_space(12.);
                widgets::muted(ui, "Backup file");
                let r = widgets::field(
                    ui,
                    TextEdit::singleline(&mut d.file)
                        .desired_width(f32::INFINITY)
                        .hint_text("Path to a JSON file"),
                );
                command_fields::named(&r, "Backup file", &d.file);
                if r.changed() {
                    d.confirmed = false;
                }
                let pick = if restore {
                    "Choose backup file"
                } else {
                    "Choose backup folder"
                };
                if ui.button(pick).clicked() {
                    let file = if restore {
                        self.picker.pick_files(pick, false).into_iter().next()
                    } else {
                        self.pick_folder(pick).map(|p| {
                            p.join(format!(
                                "project-transfer-{}.json",
                                crate::transfer::projects::now_ms()
                            ))
                        })
                    };
                    if let Some(file) = file {
                        d.file = file.to_string_lossy().into_owned();
                        d.confirmed = false;
                    }
                }
                ui.add_space(10.);
                let check = if restore {
                    "Restore global settings if present"
                } else {
                    "Include global settings"
                };
                if tick_mark::checkbox(ui, &mut d.settings, check).changed() {
                    d.confirmed = false;
                }
                if restore {
                    widgets::caution(
                        ui,
                        "Use a trusted backup. It can restore scripts and remote permissions for computers still paired with the same keys.",
                    );
                    ui.label("Project Transfer will close. Reopen it to finish the restore. A recovery copy of the current configuration will be saved in the app’s data folder.");
                    tick_mark::checkbox(
                        ui,
                        &mut d.confirmed,
                        "Replace all current projects and commands",
                    );
                } else {
                    widgets::caution(
                        ui,
                        "Choose a new file in a private folder. The backup contains readable scripts and paths.",
                    );
                }
            });
            let label = if restore {
                "Close and restore"
            } else {
                "Save backup"
            };
            dialogs::button_row(
                ui,
                label,
                restore,
                !d.file.trim().is_empty() && (!restore || d.confirmed),
            )
        });
        self.view.sheet = match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => {
                d.from_settings.map_or(Sheet::None, |s| Sheet::Settings(*s))
            }
            (_, Some(true)) => {
                let path = PathBuf::from(&d.file);
                self.act(if let Some((p, c)) = d.command {
                    Action::RunConfiguration(p, c, d.op, path, d.settings)
                } else if restore {
                    Action::Restore(path, d.settings)
                } else {
                    Action::Backup(path, d.settings)
                });
                Sheet::None
            }
            _ => Sheet::Configuration(d),
        }
    }
}

pub(super) fn description(ui: &mut Ui, op: Operation, text: &mut String) {
    ui.label(op.description());
    widgets::small_muted(
        ui,
        "Only you can use this command. Choose the file and settings each time you run it.",
    );
    ui.add_space(8.);
    command_fields::description_box(ui, text, op.description());
}
