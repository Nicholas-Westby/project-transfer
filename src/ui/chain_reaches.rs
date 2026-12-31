//! What an edit or a deletion does to the chains that have the command in
//! them, those of other projects included: said in the sheet that does it,
//! as nothing else there leads to them.

use super::widgets::code;
use crate::chain::{self, InChain};
use crate::core::{UiState, name_list};
use crate::model::{Command, CommandId, Project, ProjectId};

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
