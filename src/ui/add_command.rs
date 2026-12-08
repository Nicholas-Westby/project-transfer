//! The sheet that adds a command to a project: a new one, which can be
//! shared too, or one of the shared commands, linked or as a separate copy.
//! Its list of shared commands (`shared_list`) is where they are edited and
//! deleted too.

use super::command_editor::{command_fields, linked_note, share_box};
use super::shared_list::{live_shared, pick_shared};
use super::{App, Confirm, Sheet, dialogs};
use crate::command_text::CommandText;
use crate::core::{Action, UiState};
use crate::model::{ProjectId, SharedCommandId};
use egui::Ui;

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub project: ProjectId,
    pub text: CommandText,
    pub share: bool,
    /// Showing the shared commands rather than a new command's boxes.
    pub from_shared: bool,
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
            text: CommandText::default(),
            share: false,
            from_shared: false,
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
        let r = dialogs::sheet(ui, "add_command", 560.0, true, |ui| {
            if let Some(e) = &mut d.editing {
                return edit_shared(ui, s, e);
            }
            dialogs::sheet_title(ui, "Add command");
            if !list.is_empty() {
                ui.horizontal(|ui| {
                    if ui.selectable_label(!d.from_shared, "New command").clicked() {
                        d.from_shared = false;
                    }
                    if ui
                        .selectable_label(d.from_shared, "Shared commands")
                        .clicked()
                    {
                        d.from_shared = true;
                    }
                });
                ui.add_space(10.0);
            }
            match d.from_shared {
                true => pick_shared(ui, s, p, &list, &mut d),
                false => new_command(ui, &mut d),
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
    if !d.from_shared {
        let text = d.text.tidied();
        return Some(match d.share {
            true => Action::AddSharedCommand(d.project, text),
            false => Action::AddCommand(d.project, text),
        });
    }
    let id = d.picked?;
    Some(match d.linked {
        true => Action::LinkSharedCommand(d.project, id),
        false => Action::CopySharedCommand(d.project, id),
    })
}

fn new_command(ui: &mut Ui, d: &mut Draft) -> Option<Asked> {
    dialogs::sheet_body(ui, |ui| {
        command_fields(ui, &mut d.text);
        share_box(ui, &mut d.share);
    });
    dialogs::button_row(ui, "Add command", false, d.text.filled()).map(added)
}

fn edit_shared(ui: &mut Ui, s: &UiState, e: &mut SharedEdit) -> Option<Asked> {
    dialogs::sheet_title(ui, "Edit shared command");
    dialogs::sheet_body(ui, |ui| {
        linked_note(ui, s, e.id);
        command_fields(ui, &mut e.text);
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
