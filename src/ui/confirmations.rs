//! Confirmations for every risky action except a transfer, whose preview
//! is its own confirmation, and a command's run, which the run sheet
//! confirms. Each is worded from the current state and sent only on confirm.

use super::chain_reaches::{deletion_reaches, project_deletion_reaches};
use super::deleted_row::Deleted;
use super::{App, dialogs};
use crate::core::{Action, UiState};
use crate::model::groups::Row;
use crate::model::project_groups::GroupEdit;
use crate::model::{CommandId, FolderId, InstanceId, Permissions, ProjectId, SharedCommandId};
use crate::scratchpad::{Entry, Version};
use crate::secrets::SecretId;
use egui::Ui;

#[derive(Clone, Debug, PartialEq)]
pub enum Confirm {
    DeleteProject(ProjectId),
    RemoveFolder(ProjectId, FolderId),
    /// Of the project list. Its projects stay.
    DeleteGroup(uuid::Uuid),
    Unpair(InstanceId),
    DeleteCommand(ProjectId, CommandId),
    DeleteSharedCommand(SharedCommandId),
    DeleteSecret(SecretId),
    /// The peer and what it may do once confirmed.
    Revoke(InstanceId, Permissions),
    SendEverything,
    /// Installing the version on offer, which restarts the app.
    Update(String),
}

/// What the peer loses, in words, between the current and the new allows.
pub fn revoked_text(name: &str, old: Permissions, new: Permissions) -> String {
    let push = old.may_push_to_me && !new.may_push_to_me;
    let pull = old.may_pull_from_me && !new.may_pull_from_me;
    match (push, pull) {
        (true, true) => {
            format!("{name} will no longer be able to push to this computer or pull from it.")
        }
        (true, false) => format!(
            "{name} will no longer be able to push to this computer and overwrite its files."
        ),
        _ => format!("{name} will no longer be able to pull files from this computer."),
    }
}

impl App {
    pub(super) fn confirmations(&mut self, ui: &mut Ui, s: &UiState) {
        let Some(c) = self.view.confirm.clone() else {
            return;
        };
        let answer = match &c {
            Confirm::DeleteProject(id) => {
                let Some(p) = s.project(*id) else {
                    self.view.confirm = None;
                    return;
                };
                let what = "Project Transfer forgets this project on this computer. Its files \
                            stay on disk, and other computers keep their copy.";
                let also = [
                    super::continuous_about::project_deletion(s, p.id),
                    project_deletion_reaches(s, p.id),
                ];
                let also = also.into_iter().flatten();
                let what = also.fold(what.to_string(), |said, more| format!("{said} {more}"));
                dialogs::confirm(
                    ui,
                    "confirm",
                    &format!("Delete {}?", p.name),
                    &what,
                    "Delete project",
                    true,
                )
            }
            Confirm::RemoveFolder(pid, fid) => {
                let Some(f) = s
                    .project(*pid)
                    .and_then(|p| p.folders.iter().find(|f| f.id == *fid))
                else {
                    self.view.confirm = None;
                    return;
                };
                dialogs::confirm(
                    ui,
                    "confirm",
                    &format!("Remove {} from this project?", f.name),
                    "Its files stay on disk. Only the setup goes: the folder stops moving with \
                     this project.",
                    "Remove folder",
                    true,
                )
            }
            Confirm::DeleteGroup(id) => {
                let Some(g) = self.groups(s).get(*id).cloned() else {
                    self.view.confirm = None;
                    return;
                };
                dialogs::confirm(
                    ui,
                    "confirm",
                    &format!("Delete the group {}?", g.name),
                    &format!(
                        "Only the group goes. What is in it moves to {}, and nothing on disk \
                         changes.",
                        self.groups(s).full_name(self.groups(s).around(*id)),
                    ),
                    "Delete group",
                    true,
                )
            }
            Confirm::Unpair(id) => {
                let Some(name) = s.peer(*id).map(|p| p.peer.name.clone()) else {
                    self.view.confirm = None;
                    return;
                };
                let notes = notes_lost(s, *id);
                dialogs::confirm(
                    ui,
                    "confirm",
                    &format!("Unpair {name}?"),
                    &format!(
                        "Neither computer can push or pull until you pair them again, which \
                         needs both screens and a new code. Files on {name} are not \
                         touched.{notes}"
                    ),
                    "Unpair",
                    true,
                )
            }
            Confirm::DeleteCommand(pid, cid) => {
                let Some(c) = command(s, *pid, *cid) else {
                    self.view.confirm = None;
                    return;
                };
                let stays = match c.linked_to {
                    Some(_) => " The shared command stays, so you can add it again.",
                    None => "",
                };
                let what = match crate::remote_commands::builtin(c) {
                    Some(_) if crate::backup::Operation::of(c).is_some() => "This removes the shortcut from this project. Your backup files and configuration stay in place.".to_string(),
                    Some(crate::remote_commands::ENVIRONMENT) => "Paired computers can no longer run it. You can add it again from Add command.".into(),
                    Some(_) if crate::remote_commands::Continuous::of(c).is_some() => super::continuous_about::deletion(s, c.id),
                    Some(crate::remote_commands::COMPARE_PROJECT) => "The computers ticked for it lose access to this comparison.".into(),
                    Some(crate::remote_commands::TRANSFER_STATUS) => "The computers ticked for it can no longer check transfer status through it.".into(),
                    Some(crate::remote_commands::PUSH_FILES) => "The computers ticked for it can no longer push files to this one through it. Existing files stay on disk.".to_string(),
                    // It was never anywhere else.
                    Some(_) => "The computers ticked for it can no longer pull this project's \
                                files from this one through it. You can add it again from Add command."
                        .to_string(),
                    None if c.chain.is_some() => {
                        let others = match crate::remote_commands::runs_for_others(c) {
                            true => " Paired computers can no longer run it.",
                            false => "",
                        };
                        format!(
                            "This stops and deletes the chain. Its commands stay in this \
                             project.{others}"
                        )
                    }
                    None if crate::remote_commands::kept_here(c) => "The command is deleted here and stops being available to paired computers.".into(),
                    None => {
                        format!("The deletion reaches other computers on the next transfer.{stays}")
                    }
                };
                let what = match deletion_reaches(s, *pid, *cid) {
                    Some(chains) => format!("{what} {chains}"),
                    None => what,
                };
                let delete = match c.chain.is_some() {
                    true => "Delete chain",
                    false => "Delete command",
                };
                dialogs::confirm(
                    ui,
                    "confirm",
                    &format!("Delete {}?", c.label),
                    &what,
                    delete,
                    true,
                )
            }
            Confirm::DeleteSharedCommand(id) => {
                let Some(c) = s.shared_commands.iter().find(|c| c.id == *id && !c.deleted) else {
                    self.view.confirm = None;
                    return;
                };
                let linked = s
                    .projects
                    .iter()
                    .flat_map(|p| &p.commands)
                    .filter(|c| !c.deleted && c.linked_to == Some(*id))
                    .count();
                let kept = match linked {
                    0 => String::new(),
                    1 => "The command linked to it keeps its text and becomes a separate \
                          command. "
                        .into(),
                    n => format!(
                        "The {n} commands linked to it keep their text and become separate \
                         commands. "
                    ),
                };
                dialogs::confirm(
                    ui,
                    "confirm",
                    &format!("Delete shared command {}?", c.label),
                    &format!(
                        "{kept}Paired computers drop it from their shared commands after the \
                         next transfer."
                    ),
                    "Delete shared command",
                    true,
                )
            }
            Confirm::DeleteSecret(id) => {
                let Some(secret) = s.secrets.iter().find(|v| v.id == *id) else {
                    self.view.confirm = None;
                    return;
                };
                super::secrets_settings::confirm_deletion(ui, &s.projects, secret)
            }
            Confirm::Revoke(id, new) => {
                let Some(p) = s.peer(*id) else {
                    self.view.confirm = None;
                    return;
                };
                dialogs::confirm(
                    ui,
                    "confirm",
                    "Take back this permission?",
                    &revoked_text(&p.peer.name, p.peer.allows, *new),
                    "Take back permission",
                    true,
                )
            }
            Confirm::SendEverything => dialogs::confirm(
                ui,
                "confirm",
                "Send everything next time?",
                "The next push or pull skips the ignore list, so ignored folders such as \
                 node_modules, target and bin copy too. This can be large and slow.",
                "Send everything",
                false,
            ),
            Confirm::Update(v) => {
                if !super::update::on_offer(s, v) {
                    self.view.confirm = None;
                    return;
                }
                super::update::confirm(ui, s, v)
            }
        };
        match answer {
            None => {}
            Some(false) => self.view.confirm = None,
            Some(true) => {
                self.view.confirm = None;
                if let Confirm::DeleteCommand(_, id) = c {
                    self.view.deleted = Deleted::by_key(ui, Row::Here(id));
                }
                self.confirmed(s, c);
            }
        }
    }

    fn confirmed(&mut self, s: &UiState, c: Confirm) {
        match c {
            Confirm::DeleteProject(id) => self.act(Action::DeleteProject(id)),
            Confirm::RemoveFolder(p, f) => self.act(Action::RemoveFolder(p, f)),
            Confirm::DeleteGroup(id) => self.edit_groups(s, GroupEdit::Delete(id)),
            Confirm::Unpair(id) => self.act(Action::Unpair(id)),
            Confirm::DeleteCommand(p, c) => self.act(Action::DeleteCommand(p, c)),
            Confirm::DeleteSharedCommand(id) => self.act(Action::DeleteSharedCommand(id)),
            Confirm::DeleteSecret(id) => self.act(Action::DeleteSecret(id)),
            Confirm::Revoke(id, allows) => self.act(Action::SetAllows(id, allows)),
            Confirm::SendEverything => self.view.send_everything = true,
            Confirm::Update(_) => self.act(Action::InstallUpdate),
        }
    }
}

/// What goes from the scratchpad with the computer `id`: the notes it sent,
/// and what it wrote of the ones that have someone else's versions too.
fn notes_lost(s: &UiState, id: InstanceId) -> String {
    let its = |v: &Version| v.by.computer() == Some(id);
    let all = s.scratchpad.iter();
    let (whole, some): (Vec<&Entry>, Vec<&Entry>) = all
        .filter(|e| e.versions().any(its))
        .partition(|e| e.versions().all(its));
    let cleared = match whole.len() {
        0 => String::new(),
        1 => " The scratchpad note it sent is cleared.".to_owned(),
        n => format!(" The {n} scratchpad notes it sent are cleared."),
    };
    let of = if whole.is_empty() {
        "scratchpad"
    } else {
        "other"
    };
    let versions = match some.len() {
        0 => String::new(),
        1 => format!(" Its versions of 1 {of} note go too."),
        n => format!(" Its versions of {n} {of} notes go too."),
    };
    cleared + &versions
}

fn command(s: &UiState, p: ProjectId, c: CommandId) -> Option<&crate::model::Command> {
    s.project(p)?.commands.iter().find(|x| x.id == c)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Permissions = Permissions {
        may_push_to_me: true,
        may_pull_from_me: true,
    };

    #[test]
    fn revoking_names_what_is_lost() {
        let no_push = Permissions {
            may_push_to_me: false,
            ..ALL
        };
        assert!(revoked_text("Desktop", ALL, no_push).contains("push to this computer"));
        let none = Permissions::default();
        assert!(revoked_text("Desktop", ALL, none).contains("push to this computer or pull"));
    }
}
