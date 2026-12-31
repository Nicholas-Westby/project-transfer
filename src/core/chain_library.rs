//! Shared chains name scripts by library id. Materialize the tree against
//! each project's own commands, never by matching a possibly ambiguous label.
//! A step picked from another project is no script to share: it stays that
//! project's command, which runs in that project's folder, in the library
//! and wherever the chain is added. What the app does itself in a step, it
//! does there for the project that the chain is added to.
use super::commands::{live_command, new_command};
use super::library::live_shared;
use super::projects::{Edit, position};
use crate::chain::{self, Chain, CommandRef, Does};
use crate::model::{Command, LocalShare, Project, ProjectId, SharedCommand, SharedCommandId};
use crate::remote_commands;
use crate::shared_commands::stamp_after;
use crate::transfer::projects::now_ms;
use std::collections::HashMap;

/// A new dependency stays in this computer's library. Sharing the chain
/// must never disclose an unshared script to other computers.
fn dependency(c: &mut Command, library: &mut Vec<SharedCommand>) -> Edit<SharedCommandId> {
    if let Some(id) = c.linked_to {
        live_shared(library, id)?;
        return Ok(id);
    }
    let id = SharedCommandId::new_v4();
    let local = if c.hidden() {
        LocalShare::Hidden
    } else {
        LocalShare::Step
    };
    c.linked_to = Some(id);
    c.updated_at_ms = stamp_after(c.updated_at_ms, now_ms());
    remote_commands::keep(c);
    remote_commands::edited_here(c);
    library.push(SharedCommand {
        id,
        local: Some(local),
        label: c.label.clone(),
        line: c.line.clone(),
        description: c.description.clone(),
        input_types: c.input_types.clone(),
        created_on: c.created_on,
        updated_at_ms: c.updated_at_ms,
        deleted: false,
    });
    Ok(id)
}

/// The steps of the shared chain `key` as it is, in their order. One can
/// run a command of `source` there, picked in another project. Saved from
/// `source`, where it is its own like any other, it must not become a
/// script that every other project gets a copy of.
fn steps_now(library: &[SharedCommand], key: SharedCommandId) -> Vec<CommandRef> {
    let now = library.iter().find(|s| s.id == key);
    let Some(LocalShare::Chain(steps)) = now.and_then(|s| s.local.as_ref()) else {
        return Vec::new();
    };
    let steps = steps.numbered().into_iter();
    steps
        .filter_map(|(_, step)| step.command.command())
        .collect()
}

pub(super) fn publish(
    all: &mut [Project],
    library: &mut Vec<SharedCommand>,
    source: ProjectId,
    id: crate::model::CommandId,
) -> Edit<()> {
    let at = position(all, source)?;
    let c = live_command(&mut all[at], id)?.clone();
    let chain = c.chain.as_ref().ok_or("Choose a chain to share.")?;
    chain.check(all, &all[at])?;
    let key = c.linked_to.unwrap_or_else(SharedCommandId::new_v4);
    let now = steps_now(library, key);
    let mut turns: HashMap<_, usize> = HashMap::new();
    let steps = chain.map(|_, does| {
        let which = match does {
            Does::Command(which) if which.project.is_none() => which,
            _ => return Ok(does.clone()),
        };
        let member = live_command(&mut all[at], which.id)?;
        let there = CommandRef {
            id: which.id,
            project: Some(source),
        };
        // A chain can have the same command as a script and as one that
        // stays there. Here both read the same, so they are told apart by
        // which of them comes first.
        let script = member.linked_to.map(CommandRef::from);
        let same = |c: &&CommandRef| **c == there || Some(**c) == script;
        let mut kinds = now.iter().filter(same);
        let turn = turns.entry(which.id).or_default();
        let kind = kinds.clone().nth(*turn).or(kinds.next_back());
        *turn += 1;
        match kind {
            Some(kind) if *kind == there => Ok(there.into()),
            _ => dependency(member, library).map(Does::from),
        }
    })?;
    let saved = SharedCommand {
        id: key,
        local: Some(LocalShare::Chain(steps)),
        label: c.label,
        description: c.description,
        line: String::new(),
        input_types: vec![],
        created_on: c.created_on,
        updated_at_ms: c.updated_at_ms,
        deleted: false,
    };
    if let Some(old) = library.iter_mut().find(|s| s.id == key) {
        if !matches!(old.local, Some(LocalShare::Chain(_))) || old.deleted {
            return Err("The shared chain changed. Open it again.".into());
        }
        *old = saved.clone();
    } else {
        library.push(saved.clone());
    }
    live_command(&mut all[at], id)?.linked_to = Some(key);
    for at in 0..all.len() {
        let follows = |c: &Command| !c.deleted && c.chain.is_some() && c.linked_to == Some(key);
        let linked = all[at].commands.iter().position(follows);
        let Some(i) = linked.filter(|_| all[at].id != source) else {
            continue;
        };
        let mut p = all[at].clone();
        let chain = materialize(all, &mut p, library, &saved, true)?;
        let c = &mut p.commands[i];
        c.label.clone_from(&saved.label);
        c.description.clone_from(&saved.description);
        c.chain = Some(chain);
        c.updated_at_ms = saved.updated_at_ms;
        // A step added in another project hasn't been approved here.
        // Keep the old hashes, pausing remote runs until local review.
        all[at] = p;
    }
    Ok(())
}

/// The steps of `s` for `p`, which gets the scripts it lacks. `all` are
/// the projects whose own commands a step may name.
fn materialize(
    all: &[Project],
    p: &mut Project,
    library: &[SharedCommand],
    s: &SharedCommand,
    linked: bool,
) -> Edit<Chain> {
    let Some(LocalShare::Chain(steps)) = &s.local else {
        return Err("This library entry is not a chain.".into());
    };
    steps.check_shape()?;
    let mut added = HashMap::new();
    let chain = steps.map(|_, does| {
        let Does::Command(which) = does else {
            return Ok(does.clone());
        };
        if let Some(project) = which.project {
            return Ok(CommandRef::new(project, which.id, p.id).into());
        }
        let key = which.id;
        if let Some(id) = added.get(&key) {
            return Ok(Does::from(*id));
        }
        let script = live_shared(library, key)?;
        if script.line.trim().is_empty() || matches!(script.local, Some(LocalShare::Chain(_))) {
            return Err(
                "A step is missing its script. Edit the original chain and save it again."
                    .to_string(),
            );
        }
        let existing = p
            .commands
            .iter()
            .find(|c| linked && chain::eligible(c) && c.linked_to == Some(key));
        let id = match existing {
            Some(c) => c.id,
            None => {
                let c = instantiate(script, linked);
                let id = c.id;
                p.commands.push(c);
                id
            }
        };
        added.insert(key, id);
        Ok(Does::from(id))
    })?;
    chain.check(all, p)?;
    Ok(chain)
}

fn instantiate(s: &SharedCommand, linked: bool) -> Command {
    let at = if linked { s.updated_at_ms } else { now_ms() };
    let mut c = new_command(&s.text(), s.created_on, at, linked.then_some(s.id));
    if s.local.is_some() {
        remote_commands::keep(&mut c);
    }
    c
}

pub(super) fn add(
    all: &mut [Project],
    project: ProjectId,
    library: &[SharedCommand],
    s: &SharedCommand,
    linked: bool,
) -> Edit<()> {
    let at = position(all, project)?;
    let mut p = all[at].clone();
    let mut c = instantiate(s, linked);
    if matches!(s.local, Some(LocalShare::Chain(_))) {
        c.chain = Some(materialize(all, &mut p, library, s, linked)?);
        c.remote = None;
    }
    p.commands.push(c);
    all[at] = p;
    Ok(())
}
