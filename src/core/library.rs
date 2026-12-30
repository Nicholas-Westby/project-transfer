//! Editing and deleting the shared commands themselves. Adding one to a
//! project, linked or as a separate copy, is a project edit in `commands.rs`.

use super::Core;
use super::chain_save::{chains_follow, follows, linked};
use super::commands::command_text;
use super::projects::Edit;
use crate::chain;
use crate::command_text::CommandText;
use crate::model::{Project, SharedCommand, SharedCommandId};
use crate::remote_commands;
use crate::shared_commands::stamp_after;
use crate::transfer::projects::now_ms;

const GONE_SHARED: &str = "That shared command no longer exists.";

impl Core {
    pub(super) async fn edit_shared_command(
        &self,
        shared: SharedCommandId,
        text: CommandText,
    ) -> anyhow::Result<()> {
        self.edit_commands(|all, library| {
            let was = library.iter().find(|s| s.id == shared);
            let text = command_text(&text, was.map(|s| s.label.as_str()))?;
            edit_shared(all, library, shared, text)
        })
        .await
    }

    pub(super) async fn delete_shared_command(
        &self,
        shared: SharedCommandId,
    ) -> anyhow::Result<()> {
        self.edit_commands(|all, library| {
            let depends = |entry: &&SharedCommand| {
                let Some(crate::model::LocalShare::Chain(steps)) = &entry.local else {
                    return false;
                };
                // Without a project, a step of it is a shared command.
                !entry.deleted && steps.commands().contains(&shared.into())
            };
            if let Some(chain) = library.iter().find(depends) {
                return Err(format!(
                    "Remove this step from the shared chain `{}` before deleting it.",
                    chain.label
                ));
            }
            let s = library
                .iter_mut()
                .find(|s| s.id == shared && !s.deleted)
                .ok_or(GONE_SHARED)?;
            s.deleted = true;
            s.updated_at_ms = stamp_after(s.updated_at_ms, now_ms());
            // Commands, not projects: two computers can each have linked it
            // into the same project before they synced.
            let linked = all
                .iter()
                .flat_map(|p| &p.commands)
                .filter(|c| !c.deleted && c.linked_to == Some(shared))
                .count();
            let kept = match linked {
                0 => String::new(),
                1 => " The command linked to it keeps its text.".into(),
                n => format!(" The {n} commands linked to it keep their text."),
            };
            if s.local.is_some() {
                return Ok(format!(
                    "Removed `{}` from this computer's library.{kept}",
                    s.label
                ));
            }
            Ok(format!(
                "Deleted shared command `{}`.{kept} Paired computers drop it after the next \
                 transfer.",
                s.label
            ))
        })
        .await
    }
}

pub(super) fn live_shared(library: &[SharedCommand], id: SharedCommandId) -> Edit<&SharedCommand> {
    library
        .iter()
        .find(|s| s.id == id && !s.deleted)
        .ok_or_else(|| GONE_SHARED.to_string())
}

/// Edits the shared command; `update_commands` passes the edit on to the
/// commands linked to it.
pub(super) fn edit_shared(
    all: &mut [Project],
    library: &mut [SharedCommand],
    id: SharedCommandId,
    text: CommandText,
) -> Edit<String> {
    let s = library
        .iter_mut()
        .find(|s| s.id == id && !s.deleted)
        .ok_or(GONE_SHARED)?;
    if matches!(s.local, Some(crate::model::LocalShare::Chain(_))) {
        return Err("Edit this chain from a project that uses it.".into());
    }
    if text.local.hidden {
        s.local = Some(crate::model::LocalShare::Hidden);
    } else if s.local.is_some() {
        // Revealing the script for remote execution does not re-enable
        // its distribution to every computer by library exchange.
        s.local = Some(crate::model::LocalShare::Step);
    }
    (s.label, s.line, s.description) = (text.label, text.line, text.description);
    s.input_types = text.types;
    s.updated_at_ms = stamp_after(s.updated_at_ms, now_ms());
    let now = chain::text_hash(&s.line, &s.input_types);
    // Only a local save authorizes this edit for every linked grant.
    // Reconciliation after a transfer must leave the previous hashes alone.
    for c in all
        .iter_mut()
        .flat_map(|p| &mut p.commands)
        .filter(|c| follows(c, id))
    {
        if s.local.is_some() {
            let mut local = c.local().for_line(&s.line);
            local.hidden = text.local.hidden;
            remote_commands::keep(c);
            remote_commands::configure(c, local);
        }
        if let Some(r) = &mut c.remote {
            r.allowed_hash = now.clone();
        }
    }
    let edited = linked(all, id);
    chain::text_edited(all, &edited, None, &now);
    let said = match uses(all, id) {
        0 | 1 => format!("Saved shared command `{}`.", s.label),
        n => format!("Saved shared command `{}`, used in {n} projects.", s.label),
    };
    Ok(said + &chains_follow(all, None, &edited))
}

/// How many projects have a command linked to `id`.
fn uses(all: &[Project], id: SharedCommandId) -> usize {
    all.iter()
        .filter(|p| {
            p.commands
                .iter()
                .any(|c| !c.deleted && c.linked_to == Some(id))
        })
        .count()
}
