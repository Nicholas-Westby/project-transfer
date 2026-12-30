//! What accepting an item of a proposal makes of this computer's projects.
//! `proposed_decide` has compared it with what the sheet showed by then,
//! under the lock this runs in.

use super::chain_save::command_edited;
use super::commands::{live_command, new_command};
use super::projects::{Edit, position, project};
use super::proposed_chain;
use super::proposed_decide::CHANGED;
use crate::chain;
use crate::command_text::CommandText;
use crate::model::{Command, CommandId, InstanceId, Os, Permissions, Project, ProjectId};
use crate::proposals::{Received, What, alike};
use crate::remote_commands::{self, PULL_FILES, PULL_FILES_LABEL};
use crate::shared_commands::stamp_after;
use crate::transfer::projects::now_ms;

/// The computer that proposed it.
#[derive(Clone, Copy)]
pub(super) struct By<'a> {
    pub id: InstanceId,
    pub name: &'a str,
    /// What it may do here without any command.
    pub allows: Permissions,
}

/// Makes the change the item of `r` at `at` asks for: for a command,
/// `saved`, what the sheet showed.
pub(super) fn apply(
    all: &mut [Project],
    r: &Received,
    at: usize,
    saved: Option<CommandText>,
    by: By<'_>,
) -> Edit<(CommandId, String)> {
    let item = &r.items[at];
    let (from, from_name) = (by.id, by.name);
    let p = project(all, item.project)?;
    let name = p.name.clone();
    match (&item.what, saved) {
        (What::NewChain(n), Some(text)) => {
            proposed_chain::add(all, item.project, n, text, &r.items, by)
        }
        (What::ChangeChain(change), Some(after)) => {
            proposed_chain::change(all, item.project, change, after, &r.items, by)
        }
        (What::New(_), Some(text)) => {
            free(p, &text.label, None)?;
            let mut c = new_command(&text, Os::current(), now_ms(), None);
            remote_commands::allow(&mut c, &[from], now_ms());
            let id = c.id;
            p.commands.push(c);
            Ok((
                id,
                format!(
                    "Added command `{}` to `{name}`, as {from_name} proposed. It runs on this \
                     computer whenever {from_name} asks.",
                    text.label
                ),
            ))
        }
        (What::Change(change), Some(after)) => {
            let before = live_command(p, change.command)?.clone();
            let theirs = allowed(all, item.project, &before, from)?;
            let p = project(all, item.project)?;
            if !theirs || remote_commands::builtin(&before).is_some() || before.chain.is_some() {
                return Err(format!(
                    "`{}` no longer runs for {from_name}, so the change can't be accepted. \
                     Reject it.",
                    before.label
                ));
            }
            if after.label != before.label {
                free(p, &after.label, Some(change.command))?;
            }
            let c = live_command(p, change.command)?;
            let was = std::mem::replace(&mut c.label, after.label.clone());
            (c.line, c.description) = (after.line, after.description);
            c.input_types = after.types;
            c.minimum_s = after.minimum_s;
            remote_commands::configure(c, after.local);
            c.updated_at_ms = stamp_after(c.updated_at_ms, now_ms());
            remote_commands::edited_here(c);
            let others = match ran_for_more(c, from) {
                true => " It runs as changed for the other computers ticked for it too.",
                false => "",
            };
            // The sheet named the chains it is part of, so they go on with it.
            let (id, now) = (c.id, chain::text_hash(&c.line, &c.input_types));
            let follow = command_edited(all, item.project, id, &now);
            Ok((
                id,
                format!(
                    "Changed command `{was}` in `{name}`, as {from_name} proposed.{others}{follow}"
                ),
            ))
        }
        (What::Delete { command, .. }, Some(_)) => {
            let before = live_command(p, *command)?.clone();
            if !allowed(all, item.project, &before, from)? {
                return Err(format!(
                    "This command no longer runs for {from_name}. Reject the deletion."
                ));
            }
            let p = project(all, item.project)?;
            let c = live_command(p, *command)?;
            let label = c.label.clone();
            remote_commands::deleted_here(c);
            c.updated_at_ms = stamp_after(c.updated_at_ms, now_ms());
            Ok((
                *command,
                format!("Deleted command `{label}` from `{name}` as {from_name} proposed."),
            ))
        }
        (
            What::New(_)
            | What::Change(_)
            | What::NewChain(_)
            | What::ChangeChain(_)
            | What::Delete { .. },
            None,
        ) => Err("The command this change is to is gone from this computer. Reject it.".into()),
        (What::PushFiles | What::PullFiles, None) | (What::Groups(_), _) => Err(CHANGED.into()),
        (What::PushFiles, Some(_)) => {
            if p.commands.iter().any(|c| {
                !c.deleted && remote_commands::builtin(c) == Some(remote_commands::PUSH_FILES)
            }) {
                return Err(format!(
                    "`{name}` has Push files now. Review its permissions in the project and reject this proposal."
                ));
            }
            let c = remote_commands::push_files(&[from], now_ms());
            let id = c.id;
            p.commands.push(c);
            Ok((
                id,
                format!(
                    "Added Push files to `{name}`. {from_name} can now replace and delete \
                     its files on this computer."
                ),
            ))
        }
        (What::PullFiles, Some(_)) => {
            let has = |c: &Command| !c.deleted && remote_commands::builtin(c) == Some(PULL_FILES);
            if p.commands.iter().any(has) {
                return Err(format!(
                    "`{name}` has `{PULL_FILES_LABEL}` now. To let {from_name} pull its files, \
                     tick it for `{PULL_FILES_LABEL}` there, and reject this."
                ));
            }
            let c = remote_commands::pull_files(&[from], now_ms());
            let id = c.id;
            p.commands.push(c);
            Ok((
                id,
                format!(
                    "Added `{PULL_FILES_LABEL}` to `{name}`, as {from_name} proposed. \
                     {from_name} can copy its files from this computer whenever it asks."
                ),
            ))
        }
    }
}

/// Whether `c`, a command of `project`, runs for `computer` as it is now.
pub(super) fn allowed(
    all: &[Project],
    project: ProjectId,
    c: &Command,
    computer: InstanceId,
) -> Edit<bool> {
    let p = &all[position(all, project)?];
    Ok(remote_commands::allowed(all, p, c, computer))
}

/// Whether `c` runs for computers besides `from`.
pub(super) fn ran_for_more(c: &Command, from: InstanceId) -> bool {
    c.remote
        .as_ref()
        .is_some_and(|r| r.computers.iter().any(|id| *id != from))
}

/// No two live commands of a project have names that read alike
/// (`proposals::alike`): a program finds one by its name, and a person
/// tells them apart by it.
pub(super) fn free(p: &Project, label: &str, itself: Option<CommandId>) -> Edit<()> {
    let same = |c: &&Command| !c.deleted && Some(c.id) != itself && alike(&c.label, label);
    match p.commands.iter().find(same) {
        Some(c) => {
            let reads = match c.label == label {
                true => String::new(),
                false => format!(", which reads like `{label}`"),
            };
            Err(format!(
                "`{}` has a command named `{}` now{reads}. Rename that one, or reject this.",
                p.name, c.label
            ))
        }
        None => Ok(()),
    }
}

/// Still under the edit lock. Withdrawing direct access cannot affect
/// another computer's tick or implicitly turn off approval on a chain step.
pub(super) fn revise(
    all: &mut [Project],
    library: &mut [crate::model::SharedCommand],
    project_id: crate::model::ProjectId,
    id: CommandId,
    by: By<'_>,
    revision: &crate::proposals::Revision,
) -> Edit<String> {
    let p = project(all, project_id)?;
    let name = p.name.clone();
    let c = live_command(p, id)?;
    let remote = c.remote.as_mut().ok_or(CHANGED)?;
    if revision.remote || remote.computers.iter().any(|id| *id != by.id) {
        remote.gated = revision.gated;
    }
    if let Some(kind) = &remote.builtin {
        // What accepting it as proposed says, and how this one differs.
        let does = match kind.as_str() {
            remote_commands::PUSH_FILES => "replace and delete project files",
            _ => "copy its files from this computer",
        };
        let then = match remote.gated {
            true if remote_commands::may_anyway(by.allows, kind) => {
                remote_commands::anyway(&[by.name.to_string()], kind)
            }
            true => format!("{} can {does} once you approve each transfer", by.name),
            false => format!("{} can {does} without asking again", by.name),
        };
        return Ok(format!(
            "Added `{}` to `{name}`, as you revised it. {then}.",
            c.label
        ));
    }
    if !revision.remote {
        remote.computers.retain(|i| *i != by.id);
        if c.chain.is_some() && remote.computers.is_empty() {
            c.remote = None;
        }
    }
    let direct = if revision.remote { "can" } else { "cannot" };
    let said = format!(
        "Saved your revision of `{}` in `{name}`. {} {direct} run it directly.",
        c.label, by.name
    );
    // A newly hidden linked script must stay private in every project
    // before the library reconciles the new text.
    if let Some(key) = c.linked_to.filter(|_| c.hidden()) {
        let entry = library
            .iter_mut()
            .find(|s| s.id == key && !s.deleted)
            .ok_or(CHANGED)?;
        entry.local = Some(crate::model::LocalShare::Hidden);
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
    Ok(said)
}
