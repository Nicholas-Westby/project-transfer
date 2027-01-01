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
use crate::proposals::{Received, What, taken};
use crate::remote_commands;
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
                    "Added command `{}` to `{name}`, as {from_name} proposed.",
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
            c.confirm = after.confirm;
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
        (What::PushFiles | What::PullFiles | What::Environment, None)
        | (What::Project(_) | What::Groups(_) | What::Ignores(_), _) => Err(CHANGED.into()),
        (What::PushFiles | What::PullFiles | What::Environment, Some(text)) => {
            let (kind, label) = item.what.built_in().ok_or(CHANGED)?;
            let has = |c: &Command| !c.deleted && remote_commands::builtin(c) == Some(kind);
            if p.commands.iter().any(has) {
                return Err(format!(
                    "`{name}` has `{label}` now. To let {from_name} use it, tick it for `{label}` \
                     there, and reject this."
                ));
            }
            let mut c = match item.what {
                What::PushFiles => remote_commands::push_files(&[from], now_ms()),
                What::PullFiles => remote_commands::pull_files(&[from], now_ms()),
                _ => remote_commands::environment(&[from], now_ms()),
            };
            c.minimum_s = text.minimum_s;
            let id = c.id;
            p.commands.push(c);
            let done = format!("Added `{label}` to `{name}`, as {from_name} proposed.");
            Ok((id, done))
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

/// The sheet says so before anyone accepts it. A command can come since.
pub(super) fn free(p: &Project, label: &str, itself: Option<CommandId>) -> Edit<()> {
    match taken(p, label, itself) {
        Some(why) => Err(format!(
            "{why} Choose Revise to give this one another name, or reject it."
        )),
        None => Ok(()),
    }
}
