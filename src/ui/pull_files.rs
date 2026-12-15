//! Built-in transfers on the host. Its user picks the paired computers
//! that can push or pull files separately for each project.

use super::said;
use super::theme::Palette;
use super::tick_mark;
use super::widgets;
use super::{App, Confirm, Sheet, dialogs, links, rows};
use crate::core::FileGrant;
use crate::core::{Action, UiState, name_list};
use crate::model::{Command, CommandId, InstanceId, Project, ProjectId};
use crate::remote_commands::{PULL_FILES, PUSH_FILES, builtin};
use egui::{RichText, Ui};

const PUSH_DOES: &str = "A ticked computer or a program on it can push files into the folders below, even without general push permission. Only you can add or move these folders.";
const PUSH_GIVES: &str = "A push can replace or delete any file in these folders without asking you, including files used by commands or other projects. Only tick computers you trust.";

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

/// The transfer command in this direction, if the project has one.
pub(super) fn of(p: &Project, push: bool) -> Option<&Command> {
    let kind = if push { PUSH_FILES } else { PULL_FILES };
    let pulls = |c: &&Command| !c.deleted && builtin(c) == Some(kind);
    p.commands.iter().find(pulls)
}

/// What the command is and which folders it covers, then one box per
/// paired computer, ticked for the ones in `ticked`.
pub(super) fn file_box(ui: &mut Ui, s: &UiState, p: &Project, grant: &mut FileGrant, push: bool) {
    let ticked = &mut grant.computers;
    if grant.gated {
        widgets::small_muted(
            ui,
            "Each transfer through this command needs your approval. General push and pull permissions are separate. Turn them off under Manage paired computers to restrict file access.",
        );
    } else {
        widgets::small_muted(ui, if push { PUSH_DOES } else { WHAT_IT_DOES });
    }
    super::command_fields::description_box(
        ui,
        &mut grant.description,
        if push {
            "Receives changes from the build computer"
        } else {
            "Copies this project's files to the requesting computer"
        },
    );
    ui.add_space(10.0);
    covered(ui, p);
    ui.add_space(10.0);
    widgets::muted(ui, if push { "May push" } else { "May pull" });
    // One unpaired while the sheet was open is no longer there to tick.
    ticked.retain(|id| s.peer(*id).is_some());
    if s.peers.is_empty() {
        widgets::small_muted(
            ui,
            if push {
                "Pair a computer to let it push files here."
            } else {
                "Pair a computer to let it pull this project's files."
            },
        );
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
        super::remote_box::approval(ui, ticked, &mut grant.gated);
        widgets::caution(
            ui,
            if push && grant.gated {
                "An approved push can replace or delete any file in these folders."
            } else if push {
                PUSH_GIVES
            } else {
                WHAT_IT_GIVES
            },
        );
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
                ui.label(widgets::small_mono(at));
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
        let was = live
            .filter(|c| c.id == d.id && !c.deleted)
            .map(|c| Draft::of(d.project, c));
        let (Some(was), Some(p)) = (was.clone().next(), s.project(d.project)) else {
            self.view.sheet = Sheet::None;
            return;
        };
        let push = p
            .commands
            .iter()
            .any(|c| c.id == d.id && builtin(c) == Some(PUSH_FILES));
        let r = dialogs::sheet(ui, "pull_files", 520.0, true, |ui| {
            dialogs::sheet_title(ui, if push { "Push files" } else { "Pull files" });
            dialogs::sheet_body(ui, |ui| file_box(ui, s, p, &mut d.grant, push));
            dialogs::button_row(
                ui,
                if push {
                    "Save who may push"
                } else {
                    "Save who may pull"
                },
                false,
                true,
            )
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => self.view.sheet = Sheet::None,
            (_, Some(true)) => {
                if d != was {
                    self.act(Action::ConfigureFiles(d.project, push, d.grant));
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
        let known = push || builtin(c) == Some(PULL_FILES);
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
                            true if crate::remote_commands::gated(c) => "Approve each transfer through this command. General transfer permissions are separate.",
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
        return "Requires approval for each transfer.";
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
