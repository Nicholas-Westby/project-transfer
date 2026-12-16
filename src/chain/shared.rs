//! A chain that paired computers may run here. Its commands are the
//! project's own, and their text can change some other way than by this
//! computer's user: a transfer brings a newer one, or another computer
//! edits a shared command. So besides a hash of its steps a chain keeps
//! one of the text of each command its user allowed with it. Where any
//! differs, it runs for no other computer until they have looked it over
//! and saved it.

use super::review::hash;
use super::{Chain, member};
use crate::input_types::TypedInput;
use crate::model::{Command, CommandId, InstanceId, Project, RemoteRuns};
use crate::remote_commands;
use serde::{Deserialize, Serialize};

/// The text of one of a chain's commands, as its user allowed other
/// computers to run it with the chain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllowedText {
    pub command: CommandId,
    /// `text_hash` of it.
    pub hash: String,
}

/// Of what a command does: its text, and what its inputs take.
pub fn text_hash(line: &str, types: &[TypedInput]) -> String {
    hash(&(line, types))
}

impl Chain {
    /// The text each of its commands has in `p` now.
    pub fn texts(&self, p: &Project) -> Vec<AllowedText> {
        let commands = self.commands().into_iter();
        commands
            .filter_map(|id| {
                let c = member(p, id)?;
                Some(AllowedText {
                    command: id,
                    hash: text_hash(&c.line, &c.input_types),
                })
            })
            .collect()
    }

    /// Those of its commands that `computer` can't run here on their own.
    /// It runs them all the same by running the chain.
    pub fn new_to<'a>(&self, p: &'a Project, computer: InstanceId) -> Vec<&'a Command> {
        let commands = self.commands().into_iter();
        commands
            .filter_map(|id| member(p, id))
            .filter(|c| !remote_commands::allowed(p, c, computer))
            .collect()
    }
}

/// Lets `computers`, and no others, run the chain `c` here with the texts
/// in `seen`, which are what their user looked over.
pub fn allow(c: &mut Command, computers: Vec<InstanceId>, seen: Vec<AllowedText>) {
    let Some(chain) = &c.chain else { return };
    let used = chain.commands();
    c.remote = (!computers.is_empty()).then(|| RemoteRuns {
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

/// The commands of `chain`, which `r` says who may run, whose text isn't
/// the one its user allowed.
pub fn changed<'a>(p: &'a Project, chain: &Chain, r: &RemoteRuns) -> Vec<&'a Command> {
    let now = chain.texts(p).into_iter();
    now.filter(|t| !r.texts.contains(t))
        .filter_map(|t| member(p, t.command))
        .collect()
}

/// Whether `chain` can't run for the computers in `r` as it is now.
pub fn paused(p: &Project, chain: &Chain, r: &RemoteRuns) -> bool {
    r.allowed_hash != hash(chain) || chain.check(p).is_err() || !changed(p, chain, r).is_empty()
}

/// The chains of `p` with the command `id` in them.
pub fn with_command(p: &Project, id: CommandId) -> Vec<&Command> {
    let uses = |c: &&Command| {
        let chain = c.chain.as_ref().filter(|_| !c.deleted);
        chain.is_some_and(|chain| chain.commands().contains(&id))
    };
    p.commands.iter().filter(uses).collect()
}

/// Those of them that other computers may run here.
pub fn run_by_others(p: &Project, id: CommandId) -> Vec<&Command> {
    let mut chains = with_command(p, id);
    chains.retain(|c| remote_commands::runs_for_others(c));
    chains
}

/// This computer's user gave the commands that `which` picks the text
/// that `now` is the hash of, so the chains that other computers run go on
/// with it. With `was`, only those that had that text allowed: the rest
/// wait for their user either way.
pub fn text_edited(
    all: &mut [Project],
    which: impl Fn(&Command) -> bool,
    was: Option<&str>,
    now: &str,
) {
    for p in all {
        let picked: Vec<CommandId> = p
            .commands
            .iter()
            .filter(|c| which(c))
            .map(|c| c.id)
            .collect();
        let shared = p.commands.iter_mut().filter(|c| c.chain.is_some());
        for text in shared
            .filter_map(|c| c.remote.as_mut())
            .flat_map(|r| &mut r.texts)
        {
            if picked.contains(&text.command) && was.is_none_or(|was| text.hash == was) {
                text.hash = now.to_string();
            }
        }
    }
}

#[cfg(test)]
#[path = "shared_tests.rs"]
mod tests;
