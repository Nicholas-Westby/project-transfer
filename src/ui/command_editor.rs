//! The sheet that edits one of a project's commands, and what every command
//! sheet shares: the share box, and the note on a shared command saying
//! which projects an edit reaches. The label, description and command boxes
//! are in `command_fields`, and the box for remote runs in `remote_box`.

use super::chain_remote::edit_reaches;
pub(super) use super::command_fields::{DESCRIPTION_HEIGHT, SCRIPT_HEIGHT, command_fields, named};
use super::remote_box::{Blocked, remote_box, same};
use super::theme::Palette;
use super::tick_mark;
use super::widgets;
use super::{App, Sheet, dialogs};
use crate::command_text::CommandText;
use crate::core::{Action, UiState};
use crate::model::{Command, CommandId, InstanceId, ProjectId, SharedCommandId};
use egui::{RichText, Ui};

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub project: ProjectId,
    pub id: CommandId,
    pub text: CommandText,
    /// Add it to the shared commands too; offered while it isn't linked.
    pub share: bool,
    /// The paired computers ticked to run it here.
    pub remote: Vec<InstanceId>,
    pub gated: bool,
    /// Whether one that stays on this computer goes on staying once no
    /// computer is ticked.
    pub keep: bool,
}

impl Draft {
    pub fn of(project: ProjectId, c: &Command) -> Draft {
        Draft {
            project,
            id: c.id,
            text: c.text(),
            share: false,
            remote: kept_for(c).unwrap_or_default(),
            gated: crate::remote_commands::gated(c),
            keep: true,
        }
    }
}

/// The computers `c` runs for as it is saved; None unless it stays on
/// this computer.
fn kept_for(c: &Command) -> Option<Vec<InstanceId>> {
    c.remote.as_ref().map(|r| r.computers.clone())
}

impl App {
    pub(super) fn edit_command_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        // Deleted meanwhile, here or by a transfer: nothing is left to edit.
        let Some((linked, kept, gated)) = s
            .project(d.project)
            .and_then(|p| p.commands.iter().find(|c| c.id == d.id && !c.deleted))
            .map(|c| (c.linked_to, kept_for(c), crate::remote_commands::gated(c)))
        else {
            self.view.sheet = Sheet::None;
            return;
        };
        let r = dialogs::sheet(ui, "edit_command", 520.0, true, |ui| {
            dialogs::sheet_title(ui, "Edit command");
            dialogs::sheet_body(ui, |ui| {
                if let Some(id) = linked {
                    linked_note(ui, s, id);
                }
                command_fields(ui, &mut d.text, !d.remote.is_empty(), &s.me.input_types);
                if linked.is_none() {
                    let stays = kept.is_some() && d.keep;
                    share_box(ui, &mut d.share, not_shared(&d.remote, stays));
                }
                let blocked = match (linked, d.share) {
                    (Some(_), _) => Blocked::Linked,
                    (None, true) => Blocked::Sharing,
                    (None, false) => Blocked::No,
                };
                let keep = kept.as_ref().map(|_| &mut d.keep);
                remote_box(ui, s, d.project, &mut d.remote, &mut d.gated, keep, blocked);
                let reaches = match linked {
                    Some(shared) => {
                        edit_reaches(s, |_, c| !c.deleted && c.linked_to == Some(shared))
                    }
                    None => edit_reaches(s, |p, c| p.id == d.project && c.id == d.id),
                };
                if let Some(chains) = reaches {
                    ui.add_space(4.0);
                    widgets::caution(ui, &chains);
                }
            });
            let confirm = match linked {
                Some(_) => "Save shared command",
                None => "Save command",
            };
            dialogs::button_row(ui, confirm, false, d.text.filled())
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => self.view.sheet = Sheet::None,
            (_, Some(true)) => {
                let was = kept.as_deref().unwrap_or_default();
                if linked.is_none() && (!same(&d.remote, was) || d.gated != gated) {
                    self.act(Action::EditRemote(
                        d.project,
                        d.id,
                        d.text.tidied(),
                        d.remote.clone(),
                        d.gated,
                    ));
                } else {
                    self.act(Action::EditCommand(d.project, d.id, d.text.tidied()));
                }
                if kept.is_some() && d.remote.is_empty() && !d.keep {
                    self.act(Action::LetCommandTravel(d.project, d.id));
                }
                if d.share && linked.is_none() {
                    self.act(Action::ShareCommand(d.project, d.id));
                }
                self.view.sheet = Sheet::None;
            }
            _ => self.view.sheet = Sheet::EditCommand(d),
        }
    }
}

/// The box that also adds the command to the shared commands, linked.
/// Not `offered` to a command that runs for other computers: any computer
/// can change a shared command, and so what would run here for another.
/// Why a command with these computers ticked, or that `stays` on this
/// computer, can't be shared; None when it can.
pub(super) fn not_shared(ticked: &[InstanceId], stays: bool) -> Option<&'static str> {
    match (ticked.is_empty(), stays) {
        (false, _) => Some(
            "Not for a command that runs for other computers: any computer can change a \
             shared command.",
        ),
        (true, true) => Some(
            "Not for a command that stays on this computer: a shared command goes to every \
             computer.",
        ),
        (true, false) => None,
    }
}

/// The share tick, or `why_not` in its place.
pub(super) fn share_box(ui: &mut Ui, share: &mut bool, why_not: Option<&str>) {
    ui.add_space(8.0);
    grouped(ui, |ui| {
        ui.add_enabled_ui(why_not.is_none(), |ui| {
            tick_mark::checkbox(ui, share, "Share with other projects")
        });
        let offered =
            "Other projects can then add it from Add command, linked or as a separate copy.";
        choice_note(ui, why_not.unwrap_or(offered));
    });
}

/// Draws `add` with no gap between its lines, so they read as one item.
pub(super) fn grouped<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui)
    })
    .inner
}

/// Small print under a checkbox or radio button, lined up with its text.
pub(super) fn choice_note(ui: &mut Ui, text: impl Into<String>) {
    let left = ui.spacing().icon_width + ui.spacing().icon_spacing;
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: left as i8,
            ..Default::default()
        })
        .show(ui, |ui| widgets::small_muted(ui, text));
}

/// What an edit of shared command `id` reaches: the projects linked to it
/// here, and paired computers later.
pub(super) fn linked_note(ui: &mut Ui, s: &UiState, id: SharedCommandId) {
    let ink = Palette::of(ui.ctx()).ink;
    let names = projects_using(s, id);
    let text = match names.len() {
        0 => "No project uses it yet.".to_string(),
        _ => format!("Saving changes it in {}.", and_list(&names)),
    };
    ui.horizontal_wrapped(|ui| {
        widgets::badge(ui, "Shared");
        ui.label(RichText::new(text).color(ink));
    });
    widgets::small_muted(
        ui,
        "Paired computers get the change with their next transfer.",
    );
    ui.add_space(8.0);
}

/// The projects with a command linked to `id`, in list order.
pub(super) fn projects_using(s: &UiState, id: SharedCommandId) -> Vec<String> {
    s.projects
        .iter()
        .filter(|p| {
            p.commands
                .iter()
                .any(|c| !c.deleted && c.linked_to == Some(id))
        })
        .map(|p| p.name.clone())
        .collect()
}

/// "a", "a and b", "a, b and c"; past three, how many.
pub(super) fn and_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] if names.len() <= 3 => format!("{} and {last}", rest.join(", ")),
        _ => format!("{} projects", names.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_lists_read_as_a_sentence() {
        let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(and_list(&names(&["garden"])), "garden");
        assert_eq!(and_list(&names(&["garden", "tides"])), "garden and tides");
        assert_eq!(
            and_list(&names(&["garden", "tides", "notes"])),
            "garden, tides and notes"
        );
        assert_eq!(and_list(&names(&["a", "b", "c", "d"])), "4 projects");
    }
}
