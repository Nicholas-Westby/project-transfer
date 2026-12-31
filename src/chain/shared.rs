//! A chain that paired computers may run here. Its commands are its
//! project's own and other projects' of this computer, and their text can
//! change some other way than by this computer's user: a transfer brings a
//! newer one, or another computer edits a shared command. So besides a hash
//! of its steps a chain keeps one of the text of each command its user
//! allowed with it. Where any differs, it runs for no other computer until
//! they have looked it over and saved it.

use super::review::hash;
use super::{Chain, CommandRef, Does, Found, InChain, member};
use crate::input_types::TypedInput;
use crate::model::{Command, CommandId, InstanceId, Project, ProjectId, RemoteRuns};
use crate::remote_commands;
use serde::{Deserialize, Serialize};

/// The text of one of a chain's commands, as its user allowed other
/// computers to run it with the chain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllowedText {
    #[serde(flatten)]
    pub command: CommandRef,
    /// `text_hash` of it.
    pub hash: String,
}

/// Of what a command does: its text, and what its inputs take.
pub fn text_hash(line: &str, types: &[TypedInput]) -> String {
    hash(&(line, types))
}

impl Chain {
    /// The text each command of this chain of `p` has now.
    pub fn texts(&self, all: &[Project], p: &Project) -> Vec<AllowedText> {
        let commands = self.commands().into_iter();
        commands
            .filter_map(|which| {
                let c = member(all, p, which)?.command;
                Some(AllowedText {
                    command: which,
                    hash: text_hash(&c.line, &c.input_types),
                })
            })
            .collect()
    }

    /// What it does that `computer` can't have done here without it, by
    /// name. It has all of it done by running the chain.
    pub fn new_to(&self, all: &[Project], p: &Project, computer: InstanceId) -> Vec<String> {
        let mut names = Vec::new();
        for (_, step) in self.numbered() {
            let name = match &step.command {
                Does::Command(which) => member(all, p, *which)
                    .filter(|f| !remote_commands::allowed(all, f.project, f.command, computer))
                    .map(|f| f.title()),
                Does::BuiltIn(b) => {
                    let may = remote_commands::allowed_step(all, p, b, computer);
                    (!may).then(|| b.title())
                }
            };
            names.extend(name.filter(|name| !names.contains(name)));
        }
        names
    }
}

/// Lets `computers`, and no others, run the chain `c` here with the texts
/// in `seen`, which are what their user looked over.
pub fn allow(c: &mut Command, computers: Vec<InstanceId>, seen: Vec<AllowedText>) {
    let Some(chain) = &c.chain else { return };
    let used = chain.commands();
    c.remote = (!computers.is_empty()).then(|| RemoteRuns {
        with: None,
        stops_after: None,
        local: Default::default(),
        gated: remote_commands::gated(c),
        computers,
        allowed_hash: hash(chain),
        builtin: None,
        texts: seen
            .into_iter()
            .filter(|t| used.contains(&t.command))
            .collect(),
    });
}

/// The commands of `chain`, one of `p` that `r` says who may run, whose
/// text isn't the one its user allowed.
pub fn changed<'a>(
    all: &'a [Project],
    p: &'a Project,
    chain: &Chain,
    r: &RemoteRuns,
) -> Vec<Found<'a>> {
    let now = chain.texts(all, p).into_iter();
    now.filter(|t| !r.texts.contains(t))
        .filter_map(|t| member(all, p, t.command))
        .collect()
}

/// Whether `chain`, one of `p`, can't run for the computers in `r` as it
/// is now.
pub fn paused(all: &[Project], p: &Project, chain: &Chain, r: &RemoteRuns) -> bool {
    r.allowed_hash != hash(chain)
        || chain.check(all, p).is_err()
        || !changed(all, p, chain, r).is_empty()
}

/// The chains with the command `id` of `project` in them, those of that
/// project first.
pub fn with_command(all: &[Project], project: ProjectId, id: CommandId) -> Vec<InChain<'_>> {
    let mut used = InChain::all(all, project, id);
    used.sort_by_key(|u| u.project.id != project);
    used
}

/// Those of them that other computers may run here.
pub fn run_by_others(all: &[Project], project: ProjectId, id: CommandId) -> Vec<InChain<'_>> {
    let mut chains = with_command(all, project, id);
    chains.retain(|u| remote_commands::runs_for_others(u.chain));
    chains
}

/// This computer's user gave the commands `picked`, each named with its
/// project, the text that `now` is the hash of, so the chains that other
/// computers run go on with it. With `was`, only those that had that text
/// allowed: the rest wait for their user either way.
pub fn text_edited(
    all: &mut [Project],
    picked: &[(ProjectId, CommandId)],
    was: Option<&str>,
    now: &str,
) {
    for p in all {
        let own = p.id;
        let shared = p.commands.iter_mut().filter(|c| c.chain.is_some());
        for text in shared
            .filter_map(|c| c.remote.as_mut())
            .flat_map(|r| &mut r.texts)
        {
            let of = (text.command.of(own), text.command.id);
            if picked.contains(&of) && was.is_none_or(|was| text.hash == was) {
                text.hash = now.to_string();
            }
        }
    }
}

#[cfg(test)]
#[path = "shared_tests.rs"]
mod tests;
