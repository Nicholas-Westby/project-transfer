//! Project-scoped built-ins. Each keeps separate grants, even while
//! switching tabs in the editor.
use super::add_command::{Asked, Draft, added};
use super::pull_files::{PUSH_DOES, PUSH_GIVES, WHAT_IT_DOES, WHAT_IT_GIVES};
use super::{between, dialogs, tick_mark, widgets};
use crate::backup::Operation;
use crate::core::{FileGrant, GrantKind, UiState};
use crate::model::Project;
use crate::remote_commands::{Between, COMPARE_DESCRIPTION, STATUS_DESCRIPTION, builtin};
use egui::{Label, Ui};

/// Keep separate ticks so switching the direction never grants write
/// permission to a computer selected for a pull.
pub(super) fn built_in(ui: &mut Ui, s: &UiState, p: &Project, d: &mut Draft) -> Option<Asked> {
    super::arrows::group(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for kind in [
                GrantKind::Pull,
                GrantKind::Push,
                GrantKind::Status,
                GrantKind::Compare,
            ] {
                let on = d.configuration.is_none() && d.grant == kind;
                if super::marks::choice(ui, on, kind.command().1).clicked() {
                    d.grant = kind;
                    d.configuration = None;
                }
            }
            for op in [Operation::Backup, Operation::Restore] {
                if super::marks::choice(ui, d.configuration == Some(op), op.label()).clicked() {
                    d.configuration = Some(op);
                }
            }
        })
    });
    // As under the row of tabs over it.
    ui.add_space(10.0);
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
    let (kind, label) = d.grant.command();
    let ticked = match d.grant {
        GrantKind::Pull => &mut d.pulls,
        GrantKind::Push => &mut d.pushes,
        GrantKind::Compare => &mut d.compare,
        GrantKind::Status => &mut d.status,
    };
    let has = p
        .commands
        .iter()
        .any(|c| !c.deleted && builtin(c) == Some(kind));
    dialogs::sheet_body(ui, |ui| {
        if has {
            widgets::muted(
                ui,
                format!(
                    "This project has {label} already. Choose Edit on its row to change who can use it."
                ),
            );
        } else {
            file_box(ui, s, p, ticked, d.grant);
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

/// What the command is and which folders it covers, then one box per
/// paired computer, ticked for the ones in `ticked`.
pub(super) fn file_box(
    ui: &mut Ui,
    s: &UiState,
    p: &Project,
    grant: &mut FileGrant,
    kind: GrantKind,
) {
    let push = kind == GrantKind::Push;
    let status = kind == GrantKind::Status;
    let compare = kind == GrantKind::Compare;
    let ticked = &mut grant.computers;
    if let Some(between) = Between::of(kind.command().0, true) {
        ui.add(Label::new(between.said("each computer you tick")).wrap());
    }
    if compare {
        widgets::small_muted(ui, COMPARE_DESCRIPTION);
    } else if status {
        widgets::small_muted(ui, STATUS_DESCRIPTION);
    } else if grant.gated {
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
        if compare {
            "Lists changes without transferring files"
        } else if status {
            "Checks for changes before syncing"
        } else if push {
            "Receives changes from the build computer"
        } else {
            "Copies this project's files to the requesting computer"
        },
    );
    if status || compare {
        ui.add_space(8.0);
        super::command_fields::rate_limit(
            ui,
            &mut grant.minimum_s,
            "Applies only to this check. Automatic checks and transfers stay separate.",
        );
    }
    covered(ui, p, kind);
    widgets::next_label(
        ui,
        if compare {
            "May compare this project"
        } else if status {
            "May check transfer status"
        } else if push {
            "May push to this computer"
        } else {
            "May pull from this computer"
        },
    );
    // One unpaired while the sheet was open is no longer there to tick.
    ticked.retain(|id| s.peer(*id).is_some());
    if s.peers.is_empty() {
        widgets::small_muted(
            ui,
            if compare {
                "Pair a computer to let it compare this project."
            } else if status {
                "Pair a computer to let it check for changes."
            } else if push {
                "Pair a computer to let it push files here."
            } else {
                "Pair a computer to let it pull this project's files from this one."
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
        if grant.gated {
            between::unasked(ui, s, ticked, kind.command().0);
        }
        widgets::caution(
            ui,
            if compare {
                "A ticked computer can see relative paths and fingerprints of included files. Fingerprints can reveal predictable contents. Only you can place these folders. This grants no push or pull permission."
            } else if status {
                "Checks compare the project description and files using each computer's ignore rules. A check can read large folders. By asking many times, a ticked computer can work out how many files the project has and when it last changed. It grants no permission to push or pull."
            } else if push && grant.gated {
                "An approved push can replace or delete any file in these folders."
            } else if push {
                PUSH_GIVES
            } else {
                WHAT_IT_GIVES
            },
        );
    }
}

/// The folders a ticked computer copies from or to, by where they are here:
/// the names alone wouldn't show one that isn't where its user thinks it is.
fn covered(ui: &mut Ui, p: &Project, kind: GrantKind) {
    widgets::next_label(ui, "Folders it covers");
    // A computer that may push can have set one up, at a place it named.
    widgets::small_muted(
        ui,
        if kind == GrantKind::Compare {
            "The other computer can see names and fingerprints in these folders."
        } else if kind == GrantKind::Status {
            "Only the overall result goes to the requesting computer."
        } else if kind == GrantKind::Push {
            "Files arrive in these. Check that a push may change each one, all of it."
        } else {
            "Check that each is a folder you mean to share, all of it."
        },
    );
    for f in &p.folders {
        match &f.local_path {
            Some(path) => {
                let at = widgets::display_path(path);
                ui.label(widgets::small_mono(at));
            }
            None if matches!(kind, GrantKind::Status | GrantKind::Compare) => {
                widgets::small_muted(
                    ui,
                    format!(
                        "Choose a location for {} before checking for changes.",
                        f.name
                    ),
                );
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
