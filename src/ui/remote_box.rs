//! Remote runs on the computer that keeps the command: the box in a
//! command's sheet that says which paired computers may run it here, and
//! the badge on its row that says who that is.

use super::focus;
use super::tick_mark;
use super::widgets;
use crate::core::{PeerView, UiState, name_list};
use crate::model::{Command, InstanceId, Permissions, Project};
use crate::remote_commands::{self, PULL_FILES, PUSH_FILES, paused, runs_for_others};
use egui::Ui;

const WHAT_IT_MEANS: &str = "A ticked computer can run this command on this computer whenever it \
    or a program on it asks, even if it may not push or pull. It reads what the command prints \
    and gives the values it asks for. It can't change the command, which stays on this computer \
    from then on: transfers no longer send it, and they delete the copies other computers have.";

/// One box per paired computer, ticked for the ones in `ticked`. `keep`
/// comes with a command that stays on this computer as it is saved: with
/// no computer ticked, it is whether the command goes on staying.
pub(super) fn remote_box(
    ui: &mut Ui,
    s: &UiState,
    project: crate::model::ProjectId,
    ticked: &mut Vec<InstanceId>,
    gated: &mut bool,
    keep: Option<&mut bool>,
    shared: bool,
) {
    let heading = widgets::next_label(ui, "Remote runs");
    // One unpaired while the sheet was open is no longer there to tick.
    ticked.retain(|id| s.peer(*id).is_some());
    if s.peers.is_empty() {
        widgets::small_muted(ui, "Pair a computer to let it run this command here.");
    } else {
        let boxes = ui.scope(|ui| ticks(ui, s, ticked, true)).response.rect;
        let all = heading.rect.union(boxes);
        super::tour::mark_at(ui, super::tour::Target::Remote, all);
        approval(ui, ticked, gated);
        if shared {
            widgets::small_muted(
                ui,
                "Remote permissions apply only to this project. A shared edit from another computer pauses remote runs until you review and save the command here.",
            );
        } else if *gated {
            widgets::small_muted(
                ui,
                "You approve each run unless you already approved the whole chain. Ticked computers supply inputs and receive output.",
            );
        } else {
            widgets::small_muted(ui, WHAT_IT_MEANS);
        }
        push_cautions(ui, s, project, ticked, "command");
    }
    match keep {
        // Unticked again later, it stays unless its user says otherwise.
        Some(keep) if !ticked.is_empty() => *keep = true,
        Some(keep) if !shared => keep_box(ui, keep),
        Some(_) => {}
        None => {}
    }
}

pub(super) fn approval(ui: &mut Ui, ticked: &[InstanceId], gated: &mut bool) {
    if !ticked.is_empty() {
        tick_mark::checkbox(ui, gated, "Require approval for every remote run");
    }
}

pub(super) fn ticks(ui: &mut Ui, s: &UiState, ticked: &mut Vec<InstanceId>, enabled: bool) {
    ui.add_enabled_ui(enabled, |ui| {
        for p in &s.peers {
            let id = p.peer.id;
            let mut on = ticked.contains(&id);
            // The keyboard stays with the computer it is on, and goes to no
            // other one's box, when another computer is paired meanwhile.
            let name = &p.peer.name;
            let tick = |ui: &mut Ui| tick_mark::checkbox(ui, &mut on, name).changed();
            if focus::keep(ui, ("may run it", id), tick) {
                ticked.retain(|t| *t != id);
                if on {
                    ticked.push(id);
                }
            }
        }
    });
}

/// That a ticked computer which can change the project's files can change
/// what it runs here: `what`, a command or a chain.
pub(super) fn push_cautions(
    ui: &mut Ui,
    s: &UiState,
    project: crate::model::ProjectId,
    ticked: &[InstanceId],
    what: &str,
) {
    if let Some(caution) = push_caution(s, ticked, what) {
        widgets::caution(ui, &caution);
    }
    let may_push = |id: &InstanceId| crate::remote_commands::may_push(&s.projects, project, *id);
    if ticked.iter().any(may_push) {
        widgets::caution(
            ui,
            "A ticked computer can also use Push files here. It can change scripts that run \
             here for it. Review Push files to remove that permission.",
        );
    }
}

/// For a command that stays here and that no computer runs: whether it
/// goes on staying. Its text may be here to stay, so sending it out again
/// is asked for by name, never done for unticking or unpairing a computer.
fn keep_box(ui: &mut Ui, keep: &mut bool) {
    ui.add_space(6.0);
    tick_mark::grouped(ui, |ui| {
        tick_mark::checkbox(ui, keep, "Keep it on this computer");
        tick_mark::under(ui, |ui| match *keep {
            true => widgets::small_muted(
                ui,
                "No computer runs it now. It still stays on this computer: transfers don't send \
                 it.",
            ),
            false => widgets::caution(
                ui,
                "Saved like this, it travels with its project again: the next transfer sends it \
                 to the other computers.",
            ),
        });
    });
}

/// What the ticked computers that may push can do besides run the
/// command: it is only as fixed as the files it uses, and those they can
/// change. None when no ticked computer may push.
fn push_caution(s: &UiState, ticked: &[InstanceId], what: &str) -> Option<String> {
    let may_push = |p: &&PeerView| ticked.contains(&p.peer.id) && p.peer.allows.may_push_to_me;
    let names: Vec<String> = s.peers.iter().filter(may_push).map(name_of).collect();
    let (they, their) = match names.len() {
        0 => return None,
        1 => ("it", "its"),
        _ => ("they", "their"),
    };
    Some(format!(
        "{} may push to this computer, so {they} can change this project's files and, through \
         them, what this {what} does. To rule that out, turn off {their} pushes under Manage \
         paired computers.",
        name_list(&names)
    ))
}

fn name_of(p: &PeerView) -> String {
    p.peer.name.clone()
}

/// The boxes for a computer leave each project's grants alone. In
/// particular, pairing again restores those grants even with neither set.
pub(super) fn permission_caution(s: &UiState, p: &PeerView, allows: Permissions) -> Option<String> {
    let mut commands = 0;
    let mut status = Vec::new();
    let mut compare = Vec::new();
    let mut push = Vec::new();
    let mut pull = Vec::new();
    for project in &s.projects {
        for c in &project.commands {
            if !remote_commands::allowed(project, c, p.peer.id) {
                continue;
            }
            match remote_commands::builtin(c) {
                Some(remote_commands::COMPARE_PROJECT) => {
                    compare.push(widgets::code(&project.name))
                }
                Some(remote_commands::TRANSFER_STATUS) => status.push(widgets::code(&project.name)),
                Some(PUSH_FILES) => push.push(widgets::code(&project.name)),
                Some(PULL_FILES) => pull.push(widgets::code(&project.name)),
                None => commands += 1,
                Some(_) => {}
            }
        }
    }
    let again = p.peer.must_pair_again();
    let runs = command_caution(commands, again, allows);
    if push.is_empty() && pull.is_empty() && status.is_empty() && compare.is_empty() {
        return runs;
    }
    let mut parts: Vec<_> = runs.into_iter().collect();
    parts.push(match again {
        true => "Pairing restores project permissions even with both boxes unticked.".into(),
        false => "Project permissions apply even with both boxes unticked.".into(),
    });
    if !compare.is_empty() {
        parts.push(format!(
            "It can compare paths and file fingerprints for {}.",
            name_list(&compare)
        ));
    }
    if !status.is_empty() {
        parts.push(format!(
            "It can check transfer status for {}.",
            name_list(&status)
        ));
    }
    if !push.is_empty() {
        parts.push(format!(
            "Push files lets it replace or delete files in {} on this computer, including scripts.",
            name_list(&push)
        ));
    }
    if !pull.is_empty() {
        parts.push(format!(
            "Pull files lets it read files in {} on this computer.",
            name_list(&pull)
        ));
    }
    Some(parts.join(" "))
}

fn command_caution(count: usize, again: bool, allows: Permissions) -> Option<String> {
    let (count, those, they) = match count {
        0 => return None,
        1 => ("1 command".to_string(), "that command uses", "it does"),
        n => (format!("{n} commands"), "those commands use", "they do"),
    };
    let runs = match again {
        true => format!("Once paired, it can run {count} on this computer again, as you allowed."),
        false if allows.may_push_to_me => format!("It runs {count} on this computer."),
        false => return None,
    };
    let pushes = format!(
        "Because it may push, it can change the files {those} and, through them, what {they}."
    );
    Some(match allows.may_push_to_me {
        true => format!("{runs} {pushes}"),
        false => runs,
    })
}

/// Whether the two list the same computers, in any order.
pub(super) fn same(a: &[InstanceId], b: &[InstanceId]) -> bool {
    a.len() == b.len() && a.iter().all(|id| b.contains(id))
}

/// On the row of a command kept here: who it runs for, or that it can't
/// run for anyone as it stands.
pub(super) fn kept_badge(ui: &mut Ui, s: &UiState, p: &Project, c: &Command) {
    let Some(r) = &c.remote else { return };
    if runs_for_others(c) && paused(p, c) {
        let why = match c.chain.is_some() {
            true => {
                "A command of this chain is gone, or changed without being saved here, so other \
                 computers can't run the chain. Open Edit, look it over and save it to let them \
                 run it as it is now."
            }
            false => {
                "Its text changed without being saved here, so other computers can't run it. \
                 Open Edit and save it to let them run it as it is now."
            }
        };
        super::tips::row_badge(ui, "Remote runs paused", &c.label, why);
        return;
    }
    let names: Vec<String> = r
        .computers
        .iter()
        .filter_map(|id| s.peer(*id))
        .map(|v| v.peer.name.clone())
        .collect();
    let (text, ask) = match names.as_slice() {
        [] => {
            super::tips::row_badge(
                ui,
                "Stays on this computer",
                &c.label,
                "No other computer runs this command. It stays on this computer: transfers \
                 don't send it. Open Edit to change that.",
            );
            return;
        }
        [one] => (format!("Runs for {one}"), "it asks"),
        _ => (format!("Runs for {} computers", names.len()), "they ask"),
    };
    if r.gated {
        super::tips::row_badge(
            ui,
            "Gated",
            &c.label,
            format!(
                "You must approve each run requested by {}.",
                name_list(&names)
            ),
        );
        return;
    }
    let what = match c.chain.is_some() {
        true => "chain",
        false => "command",
    };
    super::tips::row_badge(
        ui,
        &text,
        &c.label,
        format!(
            "{} can run this {what} here whenever {ask}, and read what it prints.",
            name_list(&names)
        ),
    );
}
