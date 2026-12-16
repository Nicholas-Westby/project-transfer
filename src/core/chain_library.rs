//! Shared chains name scripts by library id. Materialize the tree against
//! each project's own commands, never by matching a possibly ambiguous label.
use super::commands::{live_command, new_command};
use super::library::live_shared;
use super::projects::{Edit, project};
use crate::chain::{self, Chain};
use crate::model::{
    Command, CommandId, LocalShare, Project, ProjectId, SharedCommand, SharedCommandId,
};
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

pub(super) fn publish(
    all: &mut [Project],
    library: &mut Vec<SharedCommand>,
    source: ProjectId,
    id: CommandId,
) -> Edit<()> {
    let p = project(all, source)?;
    let c = live_command(p, id)?.clone();
    let chain = c.chain.as_ref().ok_or("Choose a chain to share.")?;
    chain.check(p)?;
    let steps = chain.map(|_, member| dependency(live_command(p, *member)?, library))?;
    let key = c.linked_to.unwrap_or_else(SharedCommandId::new_v4);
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
    live_command(p, id)?.linked_to = Some(key);
    for p in all.iter_mut().filter(|p| p.id != source) {
        if let Some(i) = p
            .commands
            .iter()
            .position(|c| !c.deleted && c.chain.is_some() && c.linked_to == Some(key))
        {
            let chain = materialize(p, library, &saved, true)?;
            let c = &mut p.commands[i];
            c.label.clone_from(&saved.label);
            c.description.clone_from(&saved.description);
            c.chain = Some(chain);
            c.updated_at_ms = saved.updated_at_ms;
            // A step added in another project hasn't been approved here.
            // Keep the old hashes, pausing remote runs until local review.
        }
    }
    Ok(())
}

fn materialize(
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
    let chain = steps.map(|_, key| {
        if let Some(id) = added.get(key) {
            return Ok(*id);
        }
        let script = live_shared(library, *key)?;
        if script.line.trim().is_empty() || matches!(script.local, Some(LocalShare::Chain(_))) {
            return Err(
                "A step is missing its script. Edit the original chain and save it again."
                    .to_string(),
            );
        }
        let existing = p
            .commands
            .iter()
            .find(|c| linked && chain::eligible(c) && c.linked_to == Some(*key));
        let id = match existing {
            Some(c) => c.id,
            None => {
                let c = instantiate(script, linked);
                let id = c.id;
                p.commands.push(c);
                id
            }
        };
        added.insert(*key, id);
        Ok(id)
    })?;
    chain.check(p)?;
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
    p: &mut Project,
    library: &[SharedCommand],
    s: &SharedCommand,
    linked: bool,
) -> Edit<()> {
    let mut c = instantiate(s, linked);
    if matches!(s.local, Some(LocalShare::Chain(_))) {
        c.chain = Some(materialize(p, library, s, linked)?);
        c.remote = None;
    }
    p.commands.push(c);
    Ok(())
}
