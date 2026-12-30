//! Remote runs of a chain, in its editor: which paired computers may run
//! it here, and what that lets them run that they couldn't before. A
//! chain's commands need not be shared for it to run them, which nobody
//! ticking a computer would guess, so it is said for each computer.

use super::chain_outline::frame;
use super::push_caution::push_cautions;
use super::remote_box;
use super::theme::Palette;
use super::widgets::{self, code};
use crate::chain::{self, Chain, Found, InChain};
use crate::core::{UiState, name_list};
use crate::model::{Command, CommandId, InstanceId, Project, ProjectId};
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
    let own = steps.commands().iter().any(|c| c.project.is_none());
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
        let names = new.iter().map(Found::title);
        Some((s.peer(*id)?.peer.name.clone(), names.collect()))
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

/// What saving other text for the commands that `which` picks, in a sheet
/// of the project `at`, does to the chains that other computers run.
pub(super) fn edit_reaches(
    s: &UiState,
    at: ProjectId,
    which: impl Fn(&Project, &Command) -> bool,
) -> Option<String> {
    let mut chains: Vec<InChain> = Vec::new();
    for p in &s.projects {
        for c in p.commands.iter().filter(|c| which(p, c)) {
            for u in chain::run_by_others(&s.projects, p.id, c.id) {
                if !chains.iter().any(|x| x.is(&u)) {
                    chains.push(u);
                }
            }
        }
    }
    chains.sort_by_key(|u| u.project.id != at);
    let mut computers: Vec<String> = Vec::new();
    for id in chains
        .iter()
        .flat_map(|u| &u.chain.remote)
        .flat_map(|r| &r.computers)
    {
        if let Some(v) = s.peer(*id)
            && !computers.contains(&v.peer.name)
        {
            computers.push(v.peer.name.clone());
        }
    }
    let chains: Vec<String> = chains.iter().map(|u| u.named(at, code)).collect();
    let (chain, uses, it) = match chains.len() {
        0 => return None,
        1 => ("The chain", "uses", "it runs"),
        _ => ("The chains", "use", "they run"),
    };
    Some(format!(
        "{chain} {}, which {} can run on this computer, {uses} this command. Once this is \
         saved, {it} the new text.",
        name_list(&chains),
        name_list(&computers)
    ))
}

/// What deleting the command `id` of the project `p` does to the chains it
/// is in.
pub(super) fn deletion_reaches(s: &UiState, p: ProjectId, id: CommandId) -> Option<String> {
    let chains = chain::with_command(&s.projects, p, id);
    let names: Vec<String> = chains.iter().map(|u| u.named(p, code)).collect();
    let (chain, uses, each) = match names.len() {
        0 => return None,
        1 => ("The chain", "uses", "the chain"),
        _ => ("The chains", "use", "each chain"),
    };
    Some(format!(
        "{chain} {} {uses} it, and won't run until you edit {each} to replace or remove that \
         step.",
        name_list(&names)
    ))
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

/// What deleting the project `p` does to the chains of others that run its
/// commands.
pub(super) fn project_deletion_reaches(s: &UiState, p: ProjectId) -> Option<String> {
    let chains = chain::using_project(&s.projects, p);
    let names: Vec<String> = chains.iter().map(|u| u.named(p, code)).collect();
    let (chain, runs, each) = match names.len() {
        0 => return None,
        1 => ("The chain", "runs", "it"),
        _ => ("The chains", "run", "each"),
    };
    Some(format!(
        "{chain} {} {runs} commands of this project, and won't run until you edit {each} to \
         replace or remove those steps.",
        name_list(&names)
    ))
}

/// Under a step added to a chain that computers run already, as the box
/// that says it for the whole chain can be out of sight.
pub(super) fn newly_run(s: &UiState, f: Found, ticked: &[InstanceId]) -> Option<String> {
    let may = |id| crate::remote_commands::allowed(&s.projects, f.project, f.command, id);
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
        code(&f.title())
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
