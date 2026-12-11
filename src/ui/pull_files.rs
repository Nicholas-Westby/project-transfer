//! Pull files, the built-in remote command, on the computer that keeps
//! it: the box that says which paired computers may pull a project's
//! files, in the Add command sheet and in the command's own sheet, and
//! its row among the project's commands. The other computer's side is in
//! `pull_offer`.

use super::remote_box::same;
use super::said;
use super::theme::Palette;
use super::tick_mark;
use super::widgets;
use super::{App, Confirm, Sheet, dialogs, links, rows};
use crate::core::{Action, UiState, name_list};
use crate::model::{Command, CommandId, InstanceId, Project, ProjectId};
use crate::remote_commands::{PULL_FILES, builtin};
use egui::{RichText, Ui};

const WHAT_IT_DOES: &str = "A built-in command that runs nothing on this computer. A computer \
    ticked for it can copy this project's files from this computer to itself, whenever it or a \
    program on it asks, even if it may not pull otherwise.";

const WHAT_IT_GIVES: &str = "A ticked computer can copy every file in this project's folders, \
    also the ones the ignore list leaves out. It gets none of the commands and nothing outside \
    these folders, and it can't move them: only you choose where this project's folders are.";

/// Under the badge of a built-in command this version doesn't know.
pub(super) const NEWER: &str = "Built in to a newer version of Project Transfer than this copy.";

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub project: ProjectId,
    pub id: CommandId,
    /// The paired computers ticked to pull the project's files.
    pub ticked: Vec<InstanceId>,
}

impl Draft {
    pub fn of(project: ProjectId, c: &Command) -> Draft {
        Draft {
            project,
            id: c.id,
            ticked: may_pull(c),
        }
    }
}

fn may_pull(c: &Command) -> Vec<InstanceId> {
    c.remote
        .as_ref()
        .map(|r| r.computers.clone())
        .unwrap_or_default()
}

/// The Pull files command `p` has, if it has one.
pub(super) fn of(p: &Project) -> Option<&Command> {
    let pulls = |c: &&Command| !c.deleted && builtin(c) == Some(PULL_FILES);
    p.commands.iter().find(pulls)
}

/// What the command is and which folders it covers, then one box per
/// paired computer, ticked for the ones in `ticked`.
pub(super) fn pull_box(ui: &mut Ui, s: &UiState, p: &Project, ticked: &mut Vec<InstanceId>) {
    widgets::small_muted(ui, WHAT_IT_DOES);
    ui.add_space(10.0);
    covered(ui, p);
    ui.add_space(10.0);
    widgets::muted(ui, "May pull");
    // One unpaired while the sheet was open is no longer there to tick.
    ticked.retain(|id| s.peer(*id).is_some());
    if s.peers.is_empty() {
        widgets::small_muted(ui, "Pair a computer to let it pull this project's files.");
        return;
    }
    for p in &s.peers {
        let id = p.peer.id;
        let mut on = ticked.contains(&id);
        if tick_mark::checkbox(ui, &mut on, &p.peer.name).changed() {
            ticked.retain(|t| *t != id);
            if on {
                ticked.push(id);
            }
        }
    }
    if !ticked.is_empty() {
        widgets::caution(ui, WHAT_IT_GIVES);
    }
}

/// The folders a ticked computer copies from, by where they are here: the
/// names alone wouldn't show one that isn't where its user thinks it is.
fn covered(ui: &mut Ui, p: &Project) {
    widgets::muted(ui, "Folders it covers");
    // A computer that may push can have set one up, at a place it named.
    widgets::small_muted(
        ui,
        "Check that each is a folder you mean to share, all of it.",
    );
    for f in &p.folders {
        match &f.local_path {
            Some(path) => {
                let at = widgets::display_path(path);
                ui.label(widgets::mono(at).small());
            }
            None => {
                let none = format!(
                    "{} has no folder on this computer yet. Nothing of it can be copied until \
                     you choose one.",
                    f.name
                );
                widgets::small_muted(ui, none);
            }
        }
    }
}

impl App {
    /// Who may pull, for a project that has the command already.
    pub(super) fn pull_files_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        // Deleted meanwhile: nothing is left to change.
        let live = s.project(d.project).into_iter().flat_map(|p| &p.commands);
        let was = live.filter(|c| c.id == d.id && !c.deleted).map(may_pull);
        let (Some(was), Some(p)) = (was.clone().next(), s.project(d.project)) else {
            self.view.sheet = Sheet::None;
            return;
        };
        let r = dialogs::sheet(ui, "pull_files", 520.0, true, |ui| {
            dialogs::sheet_title(ui, "Pull files");
            dialogs::sheet_body(ui, |ui| pull_box(ui, s, p, &mut d.ticked));
            dialogs::button_row(ui, "Save who may pull", false, true)
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => self.view.sheet = Sheet::None,
            (_, Some(true)) => {
                if !same(&d.ticked, &was) {
                    self.act(Action::LetPullFiles(d.project, d.ticked.clone()));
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
        let known = builtin(c) == Some(PULL_FILES);
        let (_, (edit, delete)) = rows::Ends::new(ui, ("command", c.id))
            .truncate()
            .spacing(links::gap(ui))
            .show(
                ui,
                |ui| {
                    ui.label(RichText::new(&c.label).strong());
                    super::tips::badge(
                        ui,
                        "Built in",
                        match known {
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
                    let edit = known
                        && said::named(widgets::quiet(ui, "Edit", None), &of("Edit")).clicked();
                    let delete = widgets::quiet(ui, "Delete", Some(pal.removed));
                    let delete = said::named(delete, &of("Delete")).clicked();
                    (edit, delete)
                },
            );
        if delete {
            self.view.confirm = Some(Confirm::DeleteCommand(p.id, c.id));
        }
        if edit {
            self.view.sheet = Sheet::PullFiles(Draft::of(p.id, c));
        }
    }
}

/// Who may pull through `c`, on its row, and what that lets them do.
fn who_badge(ui: &mut Ui, s: &UiState, c: &Command) -> &'static str {
    let names: Vec<String> = may_pull(c)
        .iter()
        .filter_map(|id| s.peer(*id))
        .map(|v| v.peer.name.clone())
        .collect();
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
