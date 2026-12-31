//! Remote runs of a chain, in its editor: which paired computers may run
//! it here, and what that lets them run that they couldn't before. A
//! chain's commands need not be shared for it to run them, which nobody
//! ticking a computer would guess, so it is said for each computer.

use super::chain_outline::frame;
use super::push_caution::push_cautions;
use super::remote_box;
use super::theme::Palette;
use super::widgets::{self, code};
use crate::chain::{self, BuiltIn, Chain, Does, Task};
use crate::core::{UiState, name_list};
use crate::model::{Command, InstanceId, Project};
use crate::remote_commands::{self as known, allowed, allowed_step};
use egui::{Label, Ui};

const WHAT_IT_MEANS: &str = "A ticked computer can run this chain on this computer whenever it \
    or a program on it asks, even if it may not push or pull. It reads visible scripts in the \
    chain and what they print, and gives the values they ask for. It can't change the chain.";

pub(super) fn chain_box(
    ui: &mut Ui,
    s: &UiState,
    p: &Project,
    steps: &Chain,
    ticked: &mut Vec<InstanceId>,
    gated: &mut bool,
) {
    widgets::next_label(ui, "Remote runs");
    // One unpaired while the sheet was open is no longer there to tick.
    ticked.retain(|id| s.peer(*id).is_some());
    if s.peers.is_empty() {
        widgets::small_muted(ui, "Pair a computer to let it run this chain here.");
        return;
    }
    remote_box::ticks(ui, s, ticked, true);
    remote_box::approval(ui, ticked, gated);
    if *gated {
        widgets::small_muted(
            ui,
            "Ticked computers can see scripts unless hidden, supply inputs and read the output. You review the chain before it starts. Approving it covers every step and retry in that run.",
        );
    } else {
        widgets::small_muted(ui, WHAT_IT_MEANS);
    }
    for text in lets_run(s, p, steps, ticked) {
        widgets::caution(ui, &text);
    }
    push_cautions(ui, s, &steps.projects(&s.projects, p), ticked, "chain");
}

/// What the badge of the chain `steps` of `p` says it does.
pub(super) fn runs_commands_of(all: &[Project], p: &Project, steps: &Chain) -> String {
    let others = steps.projects(all, p).into_iter().skip(1);
    let others: Vec<String> = others.map(|p| p.name.clone()).collect();
    let commands = steps.commands();
    if commands.is_empty() && !steps.built_ins().is_empty() {
        return "Runs built-in commands, one after another.".into();
    }
    let own = commands.iter().any(|c| c.project.is_none());
    let whose = match (own, others.is_empty()) {
        (_, true) => "this project".to_string(),
        (true, false) => format!("this project and of {}", name_list(&others)),
        (false, false) => name_list(&others),
    };
    format!("Runs commands of {whose}, one after another.")
}

/// For the computers in `ticked`, the commands of `steps` that the chain
/// lets them run and that they can't run by themselves: one text for each
/// set of them, as computers are often ticked for the same ones.
pub(super) fn lets_run(
    s: &UiState,
    p: &Project,
    steps: &Chain,
    ticked: &[InstanceId],
) -> Vec<String> {
    for_each(ticked.iter().filter_map(|id| {
        let new = steps.new_to(&s.projects, p, *id);
        Some((s.peer(*id)?.peer.name.clone(), new))
    }))
}

/// The same for computers by name, each with the names of the commands
/// that a chain lets it run and that it can't run by itself.
pub(super) fn for_each(all: impl Iterator<Item = (String, Vec<String>)>) -> Vec<String> {
    let mut sets: Vec<(Vec<String>, Vec<String>)> = Vec::new();
    for (computer, commands) in all.filter(|(_, commands)| !commands.is_empty()) {
        match sets.iter_mut().find(|(_, set)| *set == commands) {
            Some((computers, _)) => computers.push(computer),
            None => sets.push((vec![computer], commands)),
        }
    }
    let said = sets.iter().map(|(computers, commands)| {
        let commands: Vec<String> = commands.iter().map(|c| code(c)).collect();
        lets(computers, &commands)
    });
    said.collect()
}

/// "Laptop will be able to run 2 commands you haven't shared with it …"
pub(super) fn lets(names: &[String], new: &[String]) -> String {
    let (it, who) = match names {
        [one] => ("it", one.as_str()),
        _ => ("them", "one of them"),
    };
    let all = name_list(names);
    match new {
        [one] => format!(
            "{all} will be able to run a command you haven't shared with {it}: {one}. It is \
             part of this chain, so it runs on this computer whenever {who} starts the chain, \
             without asking you. {all} still can't run it separately."
        ),
        _ => format!(
            "{all} will be able to run {} commands you haven't shared with {it}: {}. They are \
             part of this chain, so they run on this computer whenever {who} starts the chain, \
             without asking you. {all} still can't run them separately.",
            new.len(),
            name_list(new)
        ),
    }
}

/// Under a step that is new to a chain of `p` that computers run already,
/// as the box that says it for the whole chain can be out of sight.
pub(super) fn newly_run(
    s: &UiState,
    p: &Project,
    does: &Does,
    ticked: &[InstanceId],
) -> Option<String> {
    let all = &s.projects;
    let found = does
        .command()
        .and_then(|which| chain::member(all, p, which));
    let title = match (does, found) {
        (Does::BuiltIn(b), _) => b.title(),
        (_, found) => found?.title(),
    };
    let may = |id| match (does, found) {
        (Does::BuiltIn(b), _) => allowed_step(all, p, b, id),
        (_, found) => found.is_some_and(|f| allowed(all, f.project, f.command, id)),
    };
    let names: Vec<String> = ticked
        .iter()
        .filter(|id| !may(**id))
        .filter_map(|id| Some(s.peer(*id)?.peer.name.clone()))
        .collect();
    let it = match names.len() {
        0 => return None,
        1 => "it",
        _ => "them",
    };
    Some(format!(
        "New for {}: the chain will run {} for {it}, which you haven't shared with {it}.",
        name_list(&names),
        code(&title)
    ))
}

/// Why a built-in step of a chain of `p` would fail as things are now, as
/// far as this computer knows: the other one can change its mind.
pub(super) fn turned_away(s: &UiState, p: &Project, b: &BuiltIn) -> Option<String> {
    let with = b.with.as_ref()?;
    let name = &with.name;
    let Some(peer) = s.peer(with.id) else {
        return Some(format!(
            "{name} is no longer paired with this computer. Pair it again, or choose another step."
        ));
    };
    let offers = |kind: &str| {
        let mut offered = s.remote_commands.get(&with.id).into_iter().flatten();
        offered.any(|c| c.project == p.id && c.builtin.as_deref() == Some(kind))
    };
    let granted = peer.peer.granted;
    let push = granted.may_push_to_me || offers(known::PUSH_FILES);
    let pull = granted.may_pull_from_me || offers(known::PULL_FILES);
    let what = match b.task {
        Task::PushFiles if !push => "push to it",
        Task::PullFiles if !pull => "pull from it",
        Task::CompareProject if !(push || pull || offers(known::COMPARE_PROJECT)) => {
            "compare this project with its copy"
        }
        Task::TransferStatus if !(push || pull || offers(known::TRANSFER_STATUS)) => {
            "check this project against its copy"
        }
        _ => return None,
    };
    Some(format!(
        "{name} doesn't let this computer {what} now, so this step would fail. Allow it on {name}."
    ))
}

/// Why no computer can run the chain as it is kept: a command of it has
/// other text than was allowed. That text is here to read, as saving the
/// chain allows it. It comes first in the sheet, being what most will have
/// opened it for.
pub(super) fn paused_note(ui: &mut Ui, all: &[Project], p: &Project, saved: &Command) {
    let (Some(steps), Some(r)) = (&saved.chain, &saved.remote) else {
        return;
    };
    let changed = chain::changed(all, p, steps, r);
    if changed.is_empty() {
        return;
    }
    let names: Vec<String> = changed.iter().map(|f| code(&f.title())).collect();
    widgets::caution(
        ui,
        &format!(
            "Other computers can't run this chain because {} changed since you last saved it. \
             Review the scripts and inputs below. Saving lets the ticked computers run it.",
            name_list(&names)
        ),
    );
    frame(ui).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        let ink = Palette::of(ui.ctx()).ink;
        for f in changed {
            let c = f.command;
            widgets::small_muted(ui, f.title());
            ui.add(Label::new(widgets::mono(&c.line).color(ink)).wrap());
            for input in crate::command_inputs::inputs(&c.line) {
                let kind = crate::input_types::type_of(&c.input_types, &input.var);
                widgets::small_muted(ui, format!("{}: {}", input.var, kind.rule()));
            }
        }
    });
    ui.add_space(8.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(n: &[&str]) -> Vec<String> {
        n.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn what_a_chain_lets_a_computer_run_is_said_by_name() {
        assert_eq!(
            lets(
                &names(&["Laptop"]),
                &names(&["`Deploy`", "`Clear database`"])
            ),
            "Laptop will be able to run 2 commands you haven't shared with it: `Deploy` and \
             `Clear database`. They are part of this chain, so they run on this computer \
             whenever Laptop starts the chain, without asking you. Laptop still can't run them \
             separately."
        );
        assert_eq!(
            lets(&names(&["Laptop", "Desktop"]), &names(&["`Deploy`"])),
            "Laptop and Desktop will be able to run a command you haven't shared with them: \
             `Deploy`. It is part of this chain, so it runs on this computer whenever one of \
             them starts the chain, without asking you. Laptop and Desktop still can't run it \
             separately."
        );
    }
}
