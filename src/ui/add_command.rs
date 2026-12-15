//! The sheet that adds a command to a project: a new one, which can be
//! shared too, one of the shared commands, linked or as a separate copy,
//! or one the app has built in (`pull_files`). Its list of shared commands
//! (`shared_list`) is where they are edited and deleted too.

use super::chain_remote::edit_reaches;
use super::command_editor::{command_fields, linked_note, not_shared, share_box};
use super::remote_box::{Blocked, remote_box};
use super::shared_list::{live_shared, pick_shared};
use super::{App, Confirm, Sheet, dialogs, pull_files, widgets};
use crate::backup::Operation;
use crate::command_text::CommandText;
use crate::core::{Action, UiState};
use crate::model::{Command, InstanceId, Project, ProjectId, SharedCommandId};
use crate::remote_commands::{PULL_FILES_LABEL, PUSH_FILES_LABEL};
use egui::Ui;

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub project: ProjectId,
    pub chain: Box<super::chain_editor::Draft>,
    pub composing: bool,
    pub text: CommandText,
    pub share: bool,
    /// The paired computers ticked to run a new command here.
    pub remote: Vec<InstanceId>,
    pub gated: bool,
    /// Showing the shared commands rather than a new command's boxes.
    pub from_shared: bool,
    /// Showing the built-in commands instead of either.
    pub built_in: bool,
    pub configuration: Option<Operation>,
    pub backup_description: String,
    pub restore_description: String,
    /// The paired computers ticked to pull the project's files.
    pub pulls: crate::core::FileGrant,
    pub push: bool,
    pub pushes: crate::core::FileGrant,
    pub picked: Option<SharedCommandId>,
    /// Add the picked one linked rather than as a separate copy.
    pub linked: bool,
    /// A shared command being edited in place of the list.
    pub editing: Option<SharedEdit>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SharedEdit {
    pub id: SharedCommandId,
    pub text: CommandText,
}

impl Draft {
    pub fn new(project: ProjectId) -> Draft {
        Draft {
            project,
            chain: Box::new(super::chain_editor::Draft::new(project)),
            composing: false,
            text: CommandText::default(),
            share: false,
            remote: Vec::new(),
            gated: false,
            from_shared: false,
            built_in: false,
            configuration: None,
            backup_description: String::new(),
            restore_description: String::new(),
            pulls: Default::default(),
            pushes: Default::default(),
            push: false,
            picked: None,
            linked: true,
            editing: None,
        }
    }
}

/// What the sheet was asked for this frame.
pub(super) enum Asked {
    Add,
    Close,
    Edit(SharedCommandId),
    Delete(SharedCommandId),
    SaveEdit,
    EndEdit,
}

impl App {
    pub(super) fn add_command_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        let Some(p) = s.project(d.project) else {
            self.view.sheet = Sheet::None;
            return;
        };
        let list = live_shared(s);
        // One deleted meanwhile, here or by a transfer, is no longer offered.
        d.picked = d.picked.filter(|id| list.iter().any(|c| c.id == *id));
        if let Some(e) = &d.editing
            && !list.iter().any(|c| c.id == e.id)
        {
            d.editing = None;
        }
        d.from_shared &= !list.is_empty();
        let clean = *d.chain == super::chain_editor::Draft::new(d.project);
        let r = dialogs::sheet(ui, "add_command", 560.0, clean, |ui| {
            if let Some(e) = &mut d.editing {
                return edit_shared(ui, s, e);
            }
            dialogs::sheet_title(ui, "Add command");
            super::arrows::group(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let new = !d.from_shared && !d.built_in && !d.composing;
                    if super::marks::choice(ui, new, "New command").clicked() {
                        (d.from_shared, d.built_in, d.composing) = (false, false, false);
                    }
                    let shared = d.from_shared && !d.built_in && !d.composing;
                    if !list.is_empty()
                        && super::marks::choice(ui, shared, "Shared commands").clicked()
                    {
                        (d.from_shared, d.built_in, d.composing) = (true, false, false);
                    }
                    if super::marks::choice(ui, d.built_in, "Built-in commands").clicked() {
                        (d.built_in, d.composing) = (true, false);
                    }
                    if super::marks::choice(ui, d.composing, "Chain").clicked() {
                        (d.composing, d.built_in) = (true, false);
                    }
                })
            });
            ui.add_space(10.0);
            if d.composing {
                return super::chain_editor::body(ui, s, p, &mut d.chain, "Add chain").map(added);
            }
            match (d.built_in, d.from_shared) {
                (true, _) => built_in(ui, s, p, &mut d),
                (false, true) => pick_shared(ui, s, p, &list, &mut d),
                (false, false) => new_command(ui, s, &mut d),
            }
        });
        let asked = if r.dismissed {
            Some(Asked::Close)
        } else {
            r.inner
        };
        match asked {
            Some(Asked::Close) => {
                self.view.sheet = Sheet::None;
                return;
            }
            Some(Asked::Add) => {
                if let Some(a) = adding(&d) {
                    self.act(a);
                }
                self.view.sheet = Sheet::None;
                return;
            }
            Some(Asked::Edit(id)) => {
                d.editing = list
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| SharedEdit { id, text: c.text() });
            }
            Some(Asked::Delete(id)) => self.view.confirm = Some(Confirm::DeleteSharedCommand(id)),
            Some(Asked::SaveEdit) => {
                if let Some(e) = d.editing.take() {
                    self.act(Action::EditSharedCommand(e.id, e.text.tidied()));
                }
            }
            Some(Asked::EndEdit) => d.editing = None,
            None => {}
        }
        self.view.sheet = Sheet::AddCommand(d);
    }
}

/// The action the Add button sends, if the sheet holds enough for one.
fn adding(d: &Draft) -> Option<Action> {
    if d.composing {
        return Some(d.chain.save());
    }
    if d.built_in {
        if let Some(op) = d.configuration {
            let text = match op {
                Operation::Backup => &d.backup_description,
                Operation::Restore => &d.restore_description,
            };
            return Some(Action::ConfigurationCommand(
                d.project,
                None,
                op,
                text.clone(),
            ));
        }
        if d.push {
            return Some(Action::ConfigureFiles(d.project, true, d.pushes.clone()));
        }
        return Some(Action::ConfigureFiles(d.project, false, d.pulls.clone()));
    }
    if !d.from_shared {
        let text = d.text.tidied();
        // The sheet lets only one of the two be chosen.
        return Some(match (d.share, d.remote.is_empty()) {
            (true, _) => Action::AddSharedCommand(d.project, text),
            (false, true) => Action::AddCommand(d.project, text),
            (false, false) => Action::AddCommandFor(d.project, text, d.remote.clone(), d.gated),
        });
    }
    let id = d.picked?;
    Some(match d.linked {
        true => Action::LinkSharedCommand(d.project, id),
        false => Action::CopySharedCommand(d.project, id),
    })
}

fn new_command(ui: &mut Ui, s: &UiState, d: &mut Draft) -> Option<Asked> {
    dialogs::sheet_body(ui, |ui| {
        command_fields(ui, &mut d.text, !d.remote.is_empty(), &s.me.input_types);
        share_box(ui, &mut d.share, not_shared(&d.remote, false));
        let blocked = match d.share {
            true => Blocked::Sharing,
            false => Blocked::No,
        };
        remote_box(ui, s, d.project, &mut d.remote, &mut d.gated, None, blocked);
    });
    dialogs::button_row(ui, "Add command", false, d.text.filled()).map(added)
}

/// Keep separate ticks so switching the direction never grants write
/// permission to a computer selected for a pull.
fn built_in(ui: &mut Ui, s: &UiState, p: &Project, d: &mut Draft) -> Option<Asked> {
    super::arrows::row(ui, |ui| {
        for (push, label) in [(false, PULL_FILES_LABEL), (true, PUSH_FILES_LABEL)] {
            if super::marks::choice(ui, d.configuration.is_none() && d.push == push, label)
                .clicked()
            {
                d.push = push;
                d.configuration = None;
            }
        }
        for op in [Operation::Backup, Operation::Restore] {
            if super::marks::choice(ui, d.configuration == Some(op), op.label()).clicked() {
                d.configuration = Some(op);
            }
        }
    });
    if let Some(op) = d.configuration {
        let has = p
            .commands
            .iter()
            .any(|c| !c.deleted && Operation::of(c) == Some(op));
        dialogs::sheet_body(ui, |ui| {
            if has {
                widgets::muted(
                    ui,
                    format!(
                        "This project already has {}. Choose Edit on its row.",
                        op.label()
                    ),
                );
            } else {
                let text = match op {
                    Operation::Backup => &mut d.backup_description,
                    Operation::Restore => &mut d.restore_description,
                };
                super::configuration::description(ui, op, text);
            }
        });
        return dialogs::button_row(ui, &format!("Add {}", op.label()), false, !has).map(added);
    }
    let (label, ticked) = if d.push {
        (PUSH_FILES_LABEL, &mut d.pushes)
    } else {
        (PULL_FILES_LABEL, &mut d.pulls)
    };
    let has = pull_files::of(p, d.push).is_some();
    dialogs::sheet_body(ui, |ui| {
        if has {
            widgets::muted(
                ui,
                format!(
                    "This project has {label} already. Choose Edit on its row to change who can use it."
                ),
            );
        } else {
            pull_files::file_box(ui, s, p, ticked, d.push);
        }
    });
    dialogs::button_row(
        ui,
        &format!("Add {label}"),
        false,
        !has && !ticked.computers.is_empty(),
    )
    .map(added)
}

fn edit_shared(ui: &mut Ui, s: &UiState, e: &mut SharedEdit) -> Option<Asked> {
    dialogs::sheet_title(ui, "Edit shared command");
    dialogs::sheet_body(ui, |ui| {
        linked_note(ui, s, e.id);
        command_fields(ui, &mut e.text, false, &s.me.input_types);
        let linked = |_: &Project, c: &Command| !c.deleted && c.linked_to == Some(e.id);
        if let Some(chains) = edit_reaches(s, linked) {
            widgets::caution(ui, &chains);
        }
    });
    dialogs::button_row(ui, "Save shared command", false, e.text.filled()).map(|save| match save {
        true => Asked::SaveEdit,
        false => Asked::EndEdit,
    })
}

pub(super) fn added(add: bool) -> Asked {
    match add {
        true => Asked::Add,
        false => Asked::Close,
    }
}
