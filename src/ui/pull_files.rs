//! Built-in transfers on the host. Its user picks the paired computers
//! that can push or pull files separately for each project.

use super::said;
use super::theme::Palette;
use super::transfer_grant::file_box;
use super::widgets;
use super::{App, Confirm, Sheet, between, dialogs, rows};
use crate::core::FileGrant;
use crate::core::GrantKind;
use crate::core::{Action, UiState, name_list};
use crate::model::{Command, CommandId, InstanceId, Project, ProjectId};
use crate::remote_commands::{
    COMPARE_DESCRIPTION, COMPARE_PROJECT, PULL_FILES, PUSH_FILES, STATUS_DESCRIPTION,
    TRANSFER_STATUS, anyway, builtin, gated,
};
use egui::{RichText, Ui};

pub(super) const PUSH_DOES: &str = "A ticked computer or a program on it can push files into this project's folders, even without general push permission. Only you can add or move these folders.";
pub(super) const PUSH_GIVES: &str = "A push can replace or delete any file in these folders without asking you, including files used by commands or other projects. Only tick computers you trust.";

pub(super) const WHAT_IT_DOES: &str = "A built-in command that runs nothing on this computer. A computer \
    ticked for it can copy this project's files from this computer to itself, whenever it or a \
    program on it asks, even if it may not pull otherwise.";

pub(super) const WHAT_IT_GIVES: &str = "A ticked computer can copy every file in this project's folders, \
    also the ones the ignore list leaves out. It gets none of the commands and nothing outside \
    these folders, and it can't move them: only you choose where this project's folders are.";

/// Under the badge of a built-in file command that asks each time.
const GATED_DOES: &str =
    "Approve each transfer through this command. General transfer permissions are separate.";

/// Under the badge of a built-in command this version doesn't know.
pub(super) const NEWER: &str = "Built in to a newer version of Project Transfer than this copy.";

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub project: ProjectId,
    pub id: CommandId,
    /// The paired computers granted this direction of transfer.
    pub grant: FileGrant,
}

impl Draft {
    pub fn of(project: ProjectId, c: &Command) -> Draft {
        Draft {
            project,
            id: c.id,
            grant: FileGrant {
                computers: granted(c),
                description: c.description.clone(),
                gated: gated(c),
                minimum_s: c.minimum_s,
            },
        }
    }
}

fn granted(c: &Command) -> Vec<InstanceId> {
    c.remote
        .as_ref()
        .map(|r| r.computers.clone())
        .unwrap_or_default()
}

impl App {
    /// Who may pull, for a project that has the command already.
    pub(super) fn pull_files_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        // Deleted meanwhile: nothing is left to change.
        let live = s.project(d.project).into_iter().flat_map(|p| &p.commands);
        let was = live
            .filter(|c| c.id == d.id && !c.deleted)
            .map(|c| Draft::of(d.project, c));
        let (Some(was), Some(p)) = (was.clone().next(), s.project(d.project)) else {
            self.view.sheet = Sheet::None;
            return;
        };
        let Some(c) = p.commands.iter().find(|c| c.id == d.id) else {
            return;
        };
        let (kind, save) = match builtin(c) {
            Some(PUSH_FILES) => (GrantKind::Push, "Save who may push"),
            Some(PULL_FILES) => (GrantKind::Pull, "Save who may pull"),
            Some(COMPARE_PROJECT) => (GrantKind::Compare, "Save who may compare"),
            Some(TRANSFER_STATUS) => (GrantKind::Status, "Save who may check"),
            _ => {
                self.view.sheet = Sheet::None;
                return;
            }
        };
        let r = dialogs::sheet(ui, "pull_files", 520.0, true, |ui| {
            dialogs::sheet_title(ui, kind.command().1);
            dialogs::sheet_body(ui, |ui| file_box(ui, s, p, &mut d.grant, kind));
            dialogs::button_row(ui, save, false, true)
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => self.view.sheet = Sheet::None,
            (_, Some(true)) => {
                if d != was {
                    self.act(if kind == GrantKind::Compare {
                        Action::ConfigureCompare(d.project, d.grant)
                    } else if kind == GrantKind::Status {
                        Action::ConfigureStatus(d.project, d.grant)
                    } else {
                        Action::ConfigureFiles(d.project, kind == GrantKind::Push, d.grant)
                    });
                }
                self.view.sheet = Sheet::None;
            }
            _ => self.view.sheet = Sheet::PullFiles(d),
        }
    }

    /// The row of a command the app has built in: it has nothing to run
    /// here and no text to edit.
    pub(super) fn builtin_row(&mut self, ui: &mut Ui, s: &UiState, p: &Project, c: &Command) {
        let pal = Palette::of(ui.ctx());
        let ends = between::here(s, c);
        let (_, (edit, delete)) = rows::command(
            ui,
            ("command", c.id),
            |ui, _| {
                ui.label(RichText::new(&c.label).strong());
                super::tips::row_badge(ui, "Built in", &c.label, what_it_does(c));
                let ticked = between::ticked(s, c);
                if gated(c) && !ticked.is_empty() {
                    let about = match between::waits(s, c).as_slice() {
                        [] => anyway(&ticked, builtin(c).unwrap_or_default()) + ".",
                        waits => format!("Approve each request by {}.", name_list(waits)),
                    };
                    super::tips::row_badge(ui, "Gated", &c.label, about);
                }
                if ends.is_none() {
                    let update = "Update Project Transfer on this computer to use it.";
                    rows::words(ui, RichText::new(update).color(pal.muted()));
                }
            },
            |ui| {
                let of = |verb: &str| format!("{verb} {}", c.label);
                self.history_button(
                    ui,
                    s,
                    p.id,
                    crate::model::groups::Row::Here(c.id),
                    &c.label,
                    false,
                );
                let edit = ends.is_some()
                    && said::named(widgets::quiet(ui, "Edit", None), &of("Edit")).clicked();
                let delete = widgets::quiet(ui, "Delete", Some(pal.removed));
                let delete = said::named(delete, &of("Delete")).clicked();
                (edit, delete)
            },
        );
        if let Some(ends) = &ends {
            between::line(ui, ends);
        }
        if !c.description.is_empty() {
            widgets::small_muted(ui, &c.description);
        }
        if let Some(n) = c.minimum_s {
            widgets::small_muted(
                ui,
                format!("Rate limit · {}", super::command_fields::rate(n)),
            );
        }
        if delete {
            self.view.confirm = Some(Confirm::DeleteCommand(p.id, c.id));
        }
        if edit {
            self.view.sheet = Sheet::PullFiles(Draft::of(p.id, c));
        }
    }
}

/// What the badge of a built-in command says it does and gives.
fn what_it_does(c: &Command) -> String {
    match builtin(c) {
        Some(COMPARE_PROJECT) => COMPARE_DESCRIPTION.into(),
        Some(TRANSFER_STATUS) => STATUS_DESCRIPTION.into(),
        Some(PULL_FILES | PUSH_FILES) if gated(c) => GATED_DOES.into(),
        Some(PUSH_FILES) => format!("{PUSH_DOES} {PUSH_GIVES}"),
        Some(PULL_FILES) => WHAT_IT_DOES.into(),
        _ => NEWER.into(),
    }
}
