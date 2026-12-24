//! The shared commands in the Add command sheet: one is picked to add,
//! linked or as a separate copy, and each can be edited or deleted there.

use super::add_command::{Asked, Draft, added};
use super::command_editor::{and_list, projects_using};
use super::commands_view::os_name;
use super::said;
use super::theme::Palette;
use super::tick_mark::{choice_note, grouped};
use super::widgets::{self, mono};
use super::{dialogs, links, rows, tick_mark};
use crate::core::UiState;
use crate::model::{Os, Project, SharedCommand, SharedCommandId};
use egui::{ScrollArea, Ui};

pub(super) fn pick_shared(
    ui: &mut Ui,
    s: &UiState,
    p: &Project,
    list: &[&SharedCommand],
    d: &mut Draft,
) -> Option<Asked> {
    let mut asked = None;
    super::scroll::show(
        ui,
        ScrollArea::vertical()
            .max_height(260.0)
            .auto_shrink([false, true]),
        |ui| {
            // Each row's Edit and Delete too, on its line.
            super::arrows::group(ui, |ui| {
                for c in list {
                    if let Some(a) = shared_row(ui, s, p, c, d) {
                        asked = Some(a);
                    }
                    ui.add_space(8.0);
                }
            });
        },
    );
    let here = d.picked.is_some_and(|id| linked_in(p, id));
    widgets::next_label(ui, "Add it as");
    super::arrows::group(ui, |ui| {
        grouped(ui, |ui| {
            ui.add_enabled_ui(!here, |ui| {
                if tick_mark::radio(ui, d.linked, "Linked").clicked() {
                    d.linked = true;
                }
            });
            choice_note(
                ui,
                match here {
                    true => "Already linked in this project.",
                    false => "Editing it changes the shared command in every project that uses it.",
                },
            );
        });
        ui.add_space(4.0);
        grouped(ui, |ui| {
            if tick_mark::radio(ui, !d.linked, "Separate").clicked() {
                d.linked = false;
            }
            choice_note(
                ui,
                "A copy of its text as it is now. Changes to it stay in this project.",
            );
        });
    });
    let ok = d.picked.is_some() && !(d.linked && here);
    asked.or(dialogs::button_row(ui, "Add command", false, ok).map(added))
}

/// One shared command: picked with its radio, edited or deleted with its
/// buttons, and where it is used underneath.
fn shared_row(
    ui: &mut Ui,
    s: &UiState,
    p: &Project,
    c: &SharedCommand,
    d: &mut Draft,
) -> Option<Asked> {
    let pal = Palette::of(ui.ctx());
    let chain = match &c.local {
        Some(crate::model::LocalShare::Chain(steps)) => Some(steps),
        _ => None,
    };
    let (picked, (edit, delete)) = grouped(ui, |ui| {
        let row = rows::Ends::new(ui, ("shared command", c.id))
            .truncate()
            .spacing(links::gap(ui))
            .show(
                ui,
                |ui| {
                    let r = tick_mark::radio(ui, d.picked == Some(c.id), &c.label);
                    if let Some(steps) = chain {
                        ui.label(format!("Chain · {}", super::chain_editor::summary(steps)));
                    } else {
                        ui.label(mono(&c.line).color(pal.muted()));
                    }
                    r.clicked()
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = links::gap(ui);
                    let edit = chain.is_none()
                        && said::named(
                            widgets::quiet(ui, "Edit", None),
                            &format!("Edit shared command {}", c.label),
                        )
                        .clicked();
                    let delete = widgets::quiet(ui, "Delete", Some(pal.removed));
                    (
                        edit,
                        said::named(delete, &format!("Delete shared command {}", c.label))
                            .clicked(),
                    )
                },
            );
        if !c.description.is_empty() {
            choice_note(ui, &c.description);
        }
        choice_note(ui, about(s, c));
        if chain.is_some() {
            choice_note(
                ui,
                "Adds its steps too. Edit a linked chain in the project that uses it.",
            );
        }
        row
    });
    if picked {
        d.picked = Some(c.id);
        // A second link would only show the same command twice.
        if linked_in(p, c.id) {
            d.linked = false;
        }
    }
    match (delete, edit) {
        (true, _) => Some(Asked::Delete(c.id)),
        (_, true) => Some(Asked::Edit(c.id)),
        _ => None,
    }
}

/// "Used in garden-planner · Made on Windows".
fn about(s: &UiState, c: &SharedCommand) -> String {
    let names = projects_using(s, c.id);
    let used = match names.is_empty() {
        true => "Not used in a project yet".to_string(),
        false => format!("Used in {}", and_list(&names)),
    };
    match c.created_on == Os::current() {
        true => used,
        false => format!("{used} · Made on {}", os_name(c.created_on)),
    }
}

fn linked_in(p: &Project, id: SharedCommandId) -> bool {
    p.commands
        .iter()
        .any(|c| !c.deleted && c.linked_to == Some(id))
}

/// The shared commands that aren't deleted, by label.
pub(super) fn live_shared(s: &UiState) -> Vec<&SharedCommand> {
    let mut list: Vec<&SharedCommand> = s.shared_commands.iter().filter(|c| !c.deleted).collect();
    list.sort_by_key(|c| (c.label.to_lowercase(), c.id));
    list
}
