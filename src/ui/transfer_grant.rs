//! Project-scoped built-ins. Each keeps separate grants, even while
//! switching tabs in the editor.
use super::add_command::{Asked, Draft, added};
use super::grant_words::Words;
use super::{between, dialogs, tick_mark, widgets};
use crate::backup::Operation;
use crate::core::{FileGrant, GrantKind, UiState};
use crate::model::Project;
use crate::remote_commands::{Between, builtin};
use egui::{Label, Ui};

/// Keep separate ticks so switching the direction never grants write
/// permission to a computer selected for a pull.
pub(super) fn built_in(ui: &mut Ui, s: &UiState, p: &Project, d: &mut Draft) -> Option<Asked> {
    // The choices scroll with what they show: in a small window they take
    // several lines, and the buttons under them stay in sight.
    let (label, ready) = dialogs::sheet_body(ui, |ui| {
        kinds(ui, d);
        // As under the row of tabs over it.
        ui.add_space(10.0);
        match d.configuration {
            Some(op) => configuration(ui, p, d, op),
            None => granted(ui, s, p, d),
        }
    });
    dialogs::button_row(ui, &format!("Add {label}"), false, ready).map(added)
}

fn kinds(ui: &mut Ui, d: &mut Draft) {
    super::arrows::group(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for kind in [
                GrantKind::Pull,
                GrantKind::Push,
                GrantKind::Status,
                GrantKind::Compare,
                GrantKind::Environment,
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
}

/// What there is to say of a command over this computer's configuration:
/// its name, and whether it can be added.
fn configuration(ui: &mut Ui, p: &Project, d: &mut Draft, op: Operation) -> (&'static str, bool) {
    let has = p
        .commands
        .iter()
        .any(|c| !c.deleted && Operation::of(c) == Some(op));
    if has {
        let there = format!(
            "This project already has {}. Choose Edit on its row.",
            op.label()
        );
        widgets::muted(ui, there);
    } else {
        let text = match op {
            Operation::Backup => &mut d.backup_description,
            Operation::Restore => &mut d.restore_description,
        };
        super::configuration::description(ui, op, text);
    }
    (op.label(), !has)
}

/// The same for one that paired computers are ticked for.
fn granted(ui: &mut Ui, s: &UiState, p: &Project, d: &mut Draft) -> (&'static str, bool) {
    let (kind, label) = d.grant.command();
    let ticked = match d.grant {
        GrantKind::Pull => &mut d.pulls,
        GrantKind::Push => &mut d.pushes,
        GrantKind::Compare => &mut d.compare,
        GrantKind::Status => &mut d.status,
        GrantKind::Environment => &mut d.environment,
    };
    let has = p
        .commands
        .iter()
        .any(|c| !c.deleted && builtin(c) == Some(kind));
    if has {
        let there = format!(
            "This project has {label} already. Choose Edit on its row to change who can use it."
        );
        widgets::muted(ui, there);
        return (label, false);
    }
    file_box(ui, s, p, ticked, d.grant);
    // Its user runs Environment themselves; the others are for the
    // computers ticked.
    let ready = d.grant == GrantKind::Environment || !ticked.computers.is_empty();
    (label, ready)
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
    let words = Words::of(kind);
    let ticked = &mut grant.computers;
    if let Some(between) = Between::of(kind.command().0, true) {
        ui.add(Label::new(between.said("each computer you tick")).wrap());
    }
    widgets::small_muted(ui, words.does(grant.gated));
    super::command_fields::description_box(ui, &mut grant.description, words.such_as);
    if let Some(limits) = words.limits {
        ui.add_space(8.0);
        super::command_fields::rate_limit(ui, &mut grant.minimum_s, limits);
    }
    if let Some(covers) = words.covers {
        covered(ui, p, kind, covers);
    }
    widgets::next_label(ui, words.may);
    // One unpaired while the sheet was open is no longer there to tick.
    ticked.retain(|id| s.peer(*id).is_some());
    if s.peers.is_empty() {
        widgets::small_muted(ui, words.nobody);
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
        widgets::caution(ui, words.gives(grant.gated));
    }
}

/// The folders a ticked computer copies from or to, by where they are here:
/// the names alone wouldn't show one that isn't where its user thinks it is.
fn covered(ui: &mut Ui, p: &Project, kind: GrantKind, covers: &str) {
    widgets::next_label(ui, "Folders it covers");
    // A computer that may push can have set one up, at a place it named.
    widgets::small_muted(ui, covers);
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
