//! What a saved proposal lets the computer that made it do: as its options
//! ask for, or as this computer's user revised it.

use super::commands::live_command;
use super::projects::{Edit, project};
use super::proposed_apply::By;
use super::proposed_decide::CHANGED;
use crate::model::{Command, CommandId, LocalShare, Project, ProjectId, SharedCommand};
use crate::proposals::{Decision, Item, What};
use crate::remote_commands::{self, PULL_FILES, PUSH_FILES};

/// Lets `by` run the command that `item` made or changed as `decision`
/// says, and adds that to `said`, what was done with it. Still under the
/// edit lock.
pub(super) fn grant(
    all: &mut [Project],
    library: &mut [SharedCommand],
    (item, id): (&Item, CommandId),
    decision: &Decision,
    by: By<'_>,
    said: String,
) -> Edit<String> {
    let at = (item.project, id);
    if matches!(item.what, What::Delete { .. }) {
        return Ok(said);
    }
    if let Decision::Revise(r) = decision {
        set(all, library, at, by, (r.remote, r.gated))?;
        let p = project(all, item.project)?;
        let name = p.name.clone();
        let c = live_command(p, id)?;
        if let Some(then) = transfers(c, by) {
            let label = &c.label;
            return Ok(format!(
                "Added `{label}` to `{name}`, as you revised it. {then}."
            ));
        }
        let direct = if r.remote { "can" } else { "cannot" };
        return Ok(format!(
            "Saved your revision of `{}` in `{name}`. {} {direct} run it directly.",
            c.label, by.name
        ));
    }
    let options = &item.options;
    if !options.is_empty() {
        let c = live_command(project(all, item.project)?, id)?;
        // An approval that its user asks for already stays.
        let gated = options.approval || remote_commands::gated(c);
        set(all, library, at, by, (!options.no_direct, gated))?;
    }
    let c = live_command(project(all, item.project)?, id)?;
    let (name, gated) = (by.name, remote_commands::gated(c));
    let then = match &item.what {
        What::PushFiles | What::PullFiles if gated => {
            transfers(c, by).map(|then| format!(" {then}."))
        }
        What::PushFiles => Some(format!(
            " {name} can now replace and delete its files on this computer."
        )),
        What::PullFiles => Some(format!(
            " {name} can copy its files from this computer whenever it asks."
        )),
        What::New(_) if options.no_direct => {
            Some(format!(" {name} can run it only as a step of a chain."))
        }
        What::NewChain(_) if options.no_direct => Some(" Only you can run it.".into()),
        What::New(_) | What::NewChain(_) | What::Environment if gated => Some(format!(
            " It runs on this computer when {name} asks and you approve."
        )),
        What::New(_) | What::NewChain(_) | What::Environment => {
            Some(format!(" It runs on this computer whenever {name} asks."))
        }
        _ if options.approval => Some(" Runs for other computers need your approval.".into()),
        _ => None,
    };
    Ok(said + &then.unwrap_or_default())
}

/// What a built-in command that transfers files lets `by` do, if `c` is
/// one.
fn transfers(c: &Command, by: By<'_>) -> Option<String> {
    let name = by.name;
    let kind = remote_commands::builtin(c)?;
    let does = match kind {
        PUSH_FILES => "replace and delete project files",
        PULL_FILES => "copy its files from this computer",
        _ => return None,
    };
    Some(match remote_commands::gated(c) {
        true if remote_commands::may_anyway(by.allows, kind) => {
            remote_commands::anyway(&[name.to_string()], kind)
        }
        true => format!("{name} can {does} once you approve each transfer"),
        false => format!("{name} can {does} without asking again"),
    })
}

/// Withdrawing direct access cannot affect another computer's tick or
/// implicitly turn off approval on a chain step, and an approval that is
/// asked for also holds for one that only runs as such a step.
fn set(
    all: &mut [Project],
    library: &mut [SharedCommand],
    (project_id, id): (ProjectId, CommandId),
    by: By<'_>,
    (direct, gated): (bool, bool),
) -> Edit<()> {
    let c = live_command(project(all, project_id)?, id)?;
    let remote = c.remote.as_mut().ok_or(CHANGED)?;
    if gated || direct || remote.computers.iter().any(|id| *id != by.id) {
        remote.gated = gated;
    }
    if remote.builtin.is_some() {
        return Ok(());
    }
    if !direct {
        remote.computers.retain(|i| *i != by.id);
        if c.chain.is_some() && remote.computers.is_empty() {
            c.remote = None;
        }
    }
    // A newly hidden linked script must stay private in every project
    // before the library reconciles the new text.
    if let Some(key) = c.linked_to.filter(|_| c.hidden()) {
        let entry = library
            .iter_mut()
            .find(|s| s.id == key && !s.deleted)
            .ok_or(CHANGED)?;
        entry.local = Some(LocalShare::Hidden);
        for link in all
            .iter_mut()
            .flat_map(|p| &mut p.commands)
            .filter(|c| !c.deleted && c.linked_to == Some(key))
        {
            let mut local = link.local();
            local.hidden = true;
            remote_commands::configure(link, local);
        }
    }
    Ok(())
}
