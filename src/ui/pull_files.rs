//! Built-in transfers on the host. Its user picks the paired computers
//! that can push or pull files separately for each project.

use super::said;
use super::theme::Palette;
use super::transfer_grant::file_box;
use super::widgets;
use super::{App, Confirm, Sheet, dialogs, links, rows};
use crate::core::FileGrant;
use crate::core::GrantKind;
use crate::core::{Action, UiState, name_list};
use crate::model::{Command, CommandId, InstanceId, Project, ProjectId};
use crate::remote_commands::{
    COMPARE_DESCRIPTION, COMPARE_PROJECT, COMPARE_PROJECT_LABEL, PULL_FILES, PUSH_FILES,
    STATUS_DESCRIPTION, TRANSFER_STATUS, TRANSFER_STATUS_LABEL, builtin,
};
use egui::{RichText, Ui};

pub(super) const PUSH_DOES: &str = "A ticked computer or a program on it can push files into the folders below, even without general push permission. Only you can add or move these folders.";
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
                gated: crate::remote_commands::gated(c),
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
        let (kind, label, save) = match builtin(c) {
            Some(PUSH_FILES) => (GrantKind::Push, "Push files", "Save who may push"),
            Some(PULL_FILES) => (GrantKind::Pull, "Pull files", "Save who may pull"),
            Some(COMPARE_PROJECT) => (
                GrantKind::Compare,
                COMPARE_PROJECT_LABEL,
                "Save who may compare",
            ),
            Some(TRANSFER_STATUS) => (
                GrantKind::Status,
                TRANSFER_STATUS_LABEL,
                "Save who may check",
            ),
            _ => {
                self.view.sheet = Sheet::None;
                return;
            }
        };
        let r = dialogs::sheet(ui, "pull_files", 520.0, true, |ui| {
            dialogs::sheet_title(ui, label);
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
        let push = builtin(c) == Some(PUSH_FILES);
        let known = push
            || matches!(
                builtin(c),
                Some(PULL_FILES | TRANSFER_STATUS | COMPARE_PROJECT)
            );
        let (_, (edit, delete)) = rows::Ends::new(ui, ("command", c.id))
            .truncate()
            .spacing(links::gap(ui))
            .command(
                ui,
                |ui| {
                    ui.label(RichText::new(&c.label).strong());
                    super::tips::badge(
                        ui,
                        "Built in",
                        match known {
                            true if builtin(c) == Some(COMPARE_PROJECT) => COMPARE_DESCRIPTION,
                            true if builtin(c) == Some(TRANSFER_STATUS) => STATUS_DESCRIPTION,
                            true if crate::remote_commands::gated(c) => GATED_DOES,
                            true if push => PUSH_DOES,
                            true => WHAT_IT_DOES,
                            false => NEWER,
                        },
                    );
                    let what = match known {
                        true => who_badge(ui, s, c),
                        false => "Update Project Transfer on this computer to use it.",
                    };
                    ui.label(RichText::new(what).color(pal.muted()));
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = links::gap(ui);
                    let of = |verb: &str| format!("{verb} {}", c.label);
                    self.history_button(
                        ui,
                        s,
                        p.id,
                        crate::model::groups::Row::Here(c.id),
                        &c.label,
                        false,
                    );
                    let edit = known
                        && said::named(widgets::quiet(ui, "Edit", None), &of("Edit")).clicked();
                    let delete = widgets::quiet(ui, "Delete", Some(pal.removed));
                    let delete = said::named(delete, &of("Delete")).clicked();
                    (edit, delete)
                },
            );
        if !c.description.is_empty() {
            widgets::small_muted(ui, &c.description);
        }
        if delete {
            self.view.confirm = Some(Confirm::DeleteCommand(p.id, c.id));
        }
        if edit {
            self.view.sheet = Sheet::PullFiles(Draft::of(p.id, c));
        }
    }
}

/// Show who has the grant and what it lets them do.
fn who_badge(ui: &mut Ui, s: &UiState, c: &Command) -> &'static str {
    let names: Vec<String> = granted(c)
        .iter()
        .filter_map(|id| s.peer(*id))
        .map(|v| v.peer.name.clone())
        .collect();
    if crate::remote_commands::gated(c) && !names.is_empty() {
        super::tips::badge(
            ui,
            "Gated",
            format!("Approve each request by {}.", name_list(&names)),
        );
        if matches!(builtin(c), Some(TRANSFER_STATUS | COMPARE_PROJECT)) {
            return "Requires approval for each check.";
        }
        return "Requires approval for each transfer.";
    }
    if builtin(c) == Some(COMPARE_PROJECT) {
        let who = match names.as_slice() {
            [] => "No computer".to_owned(),
            [one] => one.clone(),
            _ => format!("{} computers", names.len()),
        };
        super::tips::badge(
            ui,
            &format!("{who} may compare"),
            match names.is_empty() {
                true => COMPARE_DESCRIPTION.into(),
                false => format!(
                    "{} can list the paths that differ between the two copies. Nothing is \
                     copied or deleted.",
                    name_list(&names)
                ),
            },
        );
        return "Lists differences without copying files.";
    }
    if builtin(c) == Some(TRANSFER_STATUS) {
        let text = match names.len() {
            0 => "No computer may check".to_string(),
            1 => format!("{} may check", names[0]),
            n => format!("{n} computers may check"),
        };
        super::tips::badge(
            ui,
            &text,
            if names.is_empty() {
                STATUS_DESCRIPTION.into()
            } else {
                format!("{} can check for changes.", name_list(&names))
            },
        );
        return "Reports differences without listing files.";
    }
    if builtin(c) == Some(PUSH_FILES) {
        let who = match names.as_slice() {
            [] => "No computer".into(),
            [one] => one.clone(),
            _ => format!("{} computers", names.len()),
        };
        super::tips::badge(
            ui,
            &format!("{who} may push"),
            format!("{} {PUSH_GIVES}", name_list(&names)),
        );
        return "Receives files here.";
    }
    let (text, ask, what) = match names.as_slice() {
        [] => {
            super::tips::badge(
                ui,
                "No computer may pull",
                "No computer copies this project's files through it now. Open Edit to tick one.",
            );
            return "Tick a computer in Edit to let it copy this project's files.";
        }
        [one] => (
            format!("{one} may pull"),
            "it asks",
            "Lets it copy this project's files from this computer.",
        ),
        _ => (
            format!("{} computers may pull", names.len()),
            "they ask",
            "Lets them copy this project's files from this computer.",
        ),
    };
    super::tips::badge(
        ui,
        &text,
        format!(
            "{} can copy this project's files from this computer whenever {ask}, whatever else \
         may be allowed here.",
            name_list(&names)
        ),
    );
    what
}
