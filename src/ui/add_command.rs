//! The sheet that adds a command to a project: a new one, which can be
//! shared too, one of the shared commands, linked or as a separate copy,
//! or one the app has built in (`pull_files`). Its list of shared commands
//! (`shared_list`) is where they are edited and deleted too.

use super::chain_reaches::edit_reaches;
use super::command_editor::{command_fields, linked_note, links_run, share_box};
use super::remote_box::remote_box;
use super::secret_draft::SecretDraft;
use super::shared_list::{live_shared, pick_shared};
use super::{App, Confirm, Sheet, dialogs, tour, widgets};
use crate::backup::Operation;
use crate::command_text::CommandText;
use crate::core::{Action, GrantKind, UiState};
use crate::model::{Command, InstanceId, Project, ProjectId, SharedCommandId};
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
    pub continuous: Option<super::continuous_sheet::Draft>,
    pub backup_description: String,
    pub restore_description: String,
    /// The paired computers ticked to pull the project's files.
    pub pulls: crate::core::FileGrant,
    pub(crate) grant: GrantKind,
    pub status: crate::core::FileGrant,
    pub compare: crate::core::FileGrant,
    pub environment: crate::core::FileGrant,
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
            continuous: None,
            backup_description: String::new(),
            restore_description: String::new(),
            pulls: Default::default(),
            pushes: Default::default(),
            grant: GrantKind::Pull,
            status: Default::default(),
            compare: Default::default(),
            environment: Default::default(),
            picked: None,
            linked: true,
            editing: None,
        }
    }

    /// Whether nothing typed in it would go with it. A tick is soon made
    /// again; a script isn't soon written again.
    fn blank(&self) -> bool {
        let new = Draft::new(self.project);
        let typed = |d: &Draft| [d.backup_description.clone(), d.restore_description.clone()];
        let continuous = self.continuous.as_ref();
        self.chain == new.chain
            && self.text == new.text
            && self.editing.is_none()
            && continuous.is_none_or(|c| c.description.is_empty())
            && typed(self) == typed(&new)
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
        let r = dialogs::sheet(ui, "add_command", 640.0, d.blank(), |ui| {
            if let Some(e) = &mut d.editing {
                return edit_shared(ui, s, d.project, e);
            }
            dialogs::sheet_title(ui, "Add command");
            let kinds = super::arrows::group(ui, |ui| {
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
                    ui.min_rect()
                })
            });
            tour::mark_at(ui, tour::Target::Kinds, kinds.inner);
            ui.add_space(10.0);
            if d.composing {
                return super::chain_editor::body(ui, s, p, &mut d.chain, "Add chain").map(added);
            }
            match (d.built_in, d.from_shared) {
                (true, _) => super::transfer_grant::built_in(ui, s, p, &mut d),
                (false, true) => pick_shared(ui, s, p, &list, &mut d),
                (false, false) => new_command(ui, s, &mut d, &mut self.view.secret),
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
        if let Some(continuous) = &d.continuous {
            return Some(continuous.clone().action());
        }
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
        let grant = match d.grant {
            GrantKind::Pull => &d.pulls,
            GrantKind::Push => &d.pushes,
            GrantKind::Compare => &d.compare,
            GrantKind::Status => &d.status,
            GrantKind::Environment => &d.environment,
        };
        let configure = super::pull_files::configure;
        return Some(configure(d.project, d.grant, grant.clone()));
    }
    if !d.from_shared {
        let text = d.text.tidied();
        return Some(match (d.share, d.remote.is_empty()) {
            (true, true) => Action::AddSharedCommand(d.project, text),
            (true, false) => Action::AddSharedFor(d.project, text, d.remote.clone(), d.gated),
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

fn new_command(
    ui: &mut Ui,
    s: &UiState,
    d: &mut Draft,
    secret: &mut Option<SecretDraft>,
) -> Option<Asked> {
    dialogs::sheet_body(ui, |ui| {
        let for_others = !d.remote.is_empty();
        command_fields(ui, &mut d.text, None, for_others, &s.me.input_types);
        super::host_settings::local_settings(ui, &mut d.text, &s.secrets, Some(secret));
        share_box(ui, &mut d.share);
        remote_box(ui, s, d.project, &mut d.remote, &mut d.gated, None, d.share);
    });
    dialogs::save_row(ui, "Add command", d.text.savable(None), |ui| {
        tour::offer_beside(ui, tour::Topic::Editor)
    })
    .map(added)
}

fn edit_shared(ui: &mut Ui, s: &UiState, project: ProjectId, e: &mut SharedEdit) -> Option<Asked> {
    dialogs::sheet_title(ui, "Edit shared command");
    let saved = s.shared_commands.iter().find(|c| c.id == e.id);
    let was = saved.map(|c| c.label.as_str());
    dialogs::sheet_body(ui, |ui| {
        linked_note(ui, s, e.id);
        // This sheet has no boxes: the ticks are each project's own.
        let run = links_run(s, e.id, None);
        command_fields(ui, &mut e.text, was, run.is_some(), &s.me.input_types);
        let linked = |_: &Project, c: &Command| !c.deleted && c.linked_to == Some(e.id);
        for said in run.iter().chain(&edit_reaches(s, project, linked)) {
            widgets::caution(ui, said);
        }
    });
    let savable = e.text.savable(was);
    dialogs::button_row(ui, "Save shared command", false, savable).map(|save| match save {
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
