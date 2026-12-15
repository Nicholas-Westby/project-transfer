//! Editing a project's commands, including adding a shared command to one,
//! linked or as a separate copy. Every edit here and in `library.rs` goes
//! through `update_commands`, which keeps linked commands in step with
//! their shared command.

use super::Core;
use super::chain_save::command_edited;
use super::library::{edit_shared, live_shared};
use super::projects::{Edit, project, required};
use super::pull_files::{Not, not_for};
use crate::chain;
use crate::command_text::CommandText;
use crate::model::{
    Command, CommandId, InstanceId, Os, Project, ProjectId, SharedCommand, SharedCommandId,
};
use crate::remote_commands;
use crate::shared_commands::stamp_after;
use crate::transfer::commands::update_commands;
use crate::transfer::projects::now_ms;

impl Core {
    /// Applies `f`, saves, refreshes the UI and records `f`'s sentence.
    pub(super) async fn edit_commands(
        &self,
        f: impl FnOnce(&mut Vec<Project>, &mut Vec<SharedCommand>) -> Edit<String>,
    ) -> anyhow::Result<()> {
        let text = update_commands(&self.shared, f).await?;
        self.sync_projects().await;
        self.ui.info(text);
        Ok(())
    }

    /// `computers` are the paired ones that may run it here from the start.
    pub(super) async fn add_command(
        &self,
        id: ProjectId,
        text: CommandText,
        computers: Vec<InstanceId>,
        gated: bool,
    ) -> anyhow::Result<()> {
        let paired = self.paired_among(&computers).await;
        self.edit_commands(|all, _| {
            let text = command_text(&text)?;
            let p = project(all, id)?;
            let mut c = new_command(&text, Os::current(), now_ms(), None);
            let (ids, names): (Vec<InstanceId>, Vec<String>) = paired.into_iter().unzip();
            remote_commands::allow(&mut c, &ids, now_ms());
            if let Some(r) = &mut c.remote {
                r.gated = gated;
            }
            p.commands.push(c);
            let added = format!("Added command `{}` to `{}`.", text.label, p.name);
            Ok(match names.is_empty() {
                true => added,
                false if gated => format!("{added} Each remote run needs your approval."),
                false => format!("{added} It {}", super::remote_allow::runs_for(&names)),
            })
        })
        .await
    }

    pub(super) async fn add_shared_command(
        &self,
        id: ProjectId,
        text: CommandText,
    ) -> anyhow::Result<()> {
        self.edit_commands(|all, library| {
            let text = command_text(&text)?;
            let p = project(all, id)?;
            let said = format!("Added shared command `{}` to `{}`.", text.label, p.name);
            let s = SharedCommand {
                id: SharedCommandId::new_v4(),
                label: text.label,
                line: text.line,
                description: text.description,
                input_types: text.types,
                created_on: Os::current(),
                updated_at_ms: now_ms(),
                deleted: false,
            };
            p.commands.push(linked_to(&s));
            library.push(s);
            Ok(said)
        })
        .await
    }

    /// A linked command's edit goes to its shared command, and from there to
    /// every command linked to it.
    pub(super) async fn edit_command(
        &self,
        id: ProjectId,
        cmd: CommandId,
        text: CommandText,
        policy: Option<(Vec<InstanceId>, bool)>,
    ) -> anyhow::Result<()> {
        self.edit_commands(|all, library| {
            let p = project(all, id)?;
            let c = live_command(p, cmd)?;
            if let Some(why) = not_for(c, Not::Edited) {
                return Err(why);
            }
            let text = command_text(&text)?;
            if let Some((ids, gated)) = policy {
                if c.linked_to.is_some() {
                    return Err("Unlink this shared command before allowing remote runs.".into());
                }
                remote_commands::allow(c, &ids, now_ms());
                if let Some(r) = &mut c.remote {
                    r.gated = gated;
                }
            }
            let Some(shared) = c.linked_to else {
                let said = format!("Saved command `{}`.", text.label);
                let now = chain::text_hash(&text.line, &text.types);
                (c.label, c.line, c.description) = (text.label, text.line, text.description);
                c.input_types = text.types;
                c.updated_at_ms = stamp_after(c.updated_at_ms, now_ms());
                remote_commands::edited_here(c);
                return Ok(said + &command_edited(p, cmd, &now));
            };
            edit_shared(all, library, shared, text)
        })
        .await
    }

    pub(super) async fn delete_command(&self, id: ProjectId, cmd: CommandId) -> anyhow::Result<()> {
        let mut chain = false;
        self.edit_commands(|all, _| {
            let c = live_command(project(all, id)?, cmd)?;
            chain = c.chain.is_some();
            let said = match remote_commands::kept_here(c) {
                // The other computers never had it.
                true => format!("Deleted command `{}`.", c.label),
                false => format!(
                    "Deleted command `{}`. Paired computers drop it after the next transfer.",
                    c.label
                ),
            };
            remote_commands::deleted_here(c);
            c.updated_at_ms = stamp_after(c.updated_at_ms, now_ms());
            Ok(said)
        })
        .await?;
        if chain {
            self.runs.stop(cmd);
        }
        self.stop_runs_taken_back().await;
        Ok(())
    }

    pub(super) async fn share_command(&self, id: ProjectId, cmd: CommandId) -> anyhow::Result<()> {
        self.edit_commands(|all, library| {
            let c = live_command(project(all, id)?, cmd)?;
            if let Some(why) = not_for(c, Not::Shared) {
                return Err(why);
            }
            if c.linked_to.is_some() {
                return Err(format!("`{}` is a shared command already.", c.label));
            }
            if remote_commands::runs_for_others(c) {
                return Err(format!(
                    "`{}` runs for other computers, so it can't be shared: any computer could \
                     change what a shared command runs. Untick them under Remote runs first.",
                    c.label
                ));
            }
            if remote_commands::kept_here(c) {
                return Err(format!(
                    "`{}` stays on this computer, so it can't be shared: a shared command \
                     goes to every computer. Open Edit and untick Keep it on this computer \
                     first.",
                    c.label
                ));
            }
            let s = SharedCommand {
                id: SharedCommandId::new_v4(),
                label: c.label.clone(),
                line: c.line.clone(),
                description: c.description.clone(),
                input_types: c.input_types.clone(),
                created_on: c.created_on,
                updated_at_ms: stamp_after(c.updated_at_ms, now_ms()),
                deleted: false,
            };
            c.linked_to = Some(s.id);
            c.updated_at_ms = s.updated_at_ms;
            let text = format!(
                "Shared `{}`. Add it to other projects from Add command.",
                s.label
            );
            library.push(s);
            Ok(text)
        })
        .await
    }

    pub(super) async fn unlink_command(&self, id: ProjectId, cmd: CommandId) -> anyhow::Result<()> {
        self.edit_commands(|all, _| {
            let p = project(all, id)?;
            let name = p.name.clone();
            let c = live_command(p, cmd)?;
            if c.linked_to.take().is_none() {
                return Err(format!("`{}` isn't linked to a shared command.", c.label));
            }
            c.updated_at_ms = stamp_after(c.updated_at_ms, now_ms());
            Ok(format!(
                "Unlinked `{}` in `{name}`. It keeps its text and no longer follows the shared \
                 command.",
                c.label
            ))
        })
        .await
    }

    pub(super) async fn link_shared_command(
        &self,
        id: ProjectId,
        shared: SharedCommandId,
    ) -> anyhow::Result<()> {
        self.edit_commands(|all, library| {
            let s = live_shared(library, shared)?;
            let p = project(all, id)?;
            if p.commands
                .iter()
                .any(|c| !c.deleted && c.linked_to == Some(shared))
            {
                return Err(format!("`{}` is linked in `{}` already.", s.label, p.name));
            }
            p.commands.push(linked_to(s));
            Ok(format!(
                "Added `{}` to `{}`, linked to the shared command.",
                s.label, p.name
            ))
        })
        .await
    }

    pub(super) async fn copy_shared_command(
        &self,
        id: ProjectId,
        shared: SharedCommandId,
    ) -> anyhow::Result<()> {
        self.edit_commands(|all, library| {
            let s = live_shared(library, shared)?;
            let p = project(all, id)?;
            // Made where the text was written, so another system still warns.
            p.commands
                .push(new_command(&s.text(), s.created_on, now_ms(), None));
            Ok(format!(
                "Added a separate copy of `{}` to `{}`.",
                s.label, p.name
            ))
        })
        .await
    }
}

const GONE_COMMAND: &str = "That command no longer exists.";

pub(super) fn live_command(p: &mut Project, id: CommandId) -> Edit<&mut Command> {
    p.commands
        .iter_mut()
        .find(|c| c.id == id && !c.deleted)
        .ok_or_else(|| GONE_COMMAND.to_string())
}

pub(super) fn new_command(
    text: &CommandText,
    created_on: Os,
    at_ms: i64,
    linked_to: Option<SharedCommandId>,
) -> Command {
    Command {
        id: CommandId::new_v4(),
        label: text.label.clone(),
        line: text.line.clone(),
        description: text.description.clone(),
        input_types: text.types.clone(),
        created_on,
        updated_at_ms: at_ms,
        deleted: false,
        chain: None,
        last_run_hash: None,
        linked_to,
        remote: None,
    }
}

/// A new command following `s`, carrying its version as every linked
/// command does.
fn linked_to(s: &SharedCommand) -> Command {
    new_command(&s.text(), s.created_on, s.updated_at_ms, Some(s.id))
}

/// The text as saved, once it has a label and something to run.
pub(super) fn command_text(text: &CommandText) -> Edit<CommandText> {
    let text = text.tidied();
    required(&text.label, "Enter a label for the command.")?;
    required(&text.line, "Enter the command to run.")?;
    Ok(text)
}
