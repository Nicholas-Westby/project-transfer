//! Built-in transfers on the host. Its user picks the paired computers
//! that can push or pull files separately for each project.

use super::chain_save::not_a_command;
use super::projects::project;
use super::{Core, name_list};
use crate::model::{Command, InstanceId, ProjectId};
use crate::remote_commands::{self, PULL_FILES, PULL_FILES_LABEL, PUSH_FILES, PUSH_FILES_LABEL};
use crate::remote_commands::{
    COMPARE_PROJECT, COMPARE_PROJECT_LABEL, TRANSFER_STATUS, TRANSFER_STATUS_LABEL,
};
use crate::transfer::projects::now_ms;

#[derive(Default, Clone, Debug, PartialEq)]
pub struct FileGrant {
    pub computers: Vec<InstanceId>,
    pub description: String,
    pub gated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum GrantKind {
    Pull,
    Push,
    Status,
    Compare,
}

impl GrantKind {
    /// What the command that gives it is stored as, and its name.
    pub(crate) fn command(self) -> (&'static str, &'static str) {
        match self {
            GrantKind::Pull => (PULL_FILES, PULL_FILES_LABEL),
            GrantKind::Push => (PUSH_FILES, PUSH_FILES_LABEL),
            GrantKind::Compare => (COMPARE_PROJECT, COMPARE_PROJECT_LABEL),
            GrantKind::Status => (TRANSFER_STATUS, TRANSFER_STATUS_LABEL),
        }
    }
}

impl Core {
    /// Which paired computers may copy the project's files from this one.
    /// A project has the command once: ticking others changes that one.
    pub(super) async fn let_files(
        &self,
        id: ProjectId,
        grant: FileGrant,
        kind: GrantKind,
    ) -> anyhow::Result<()> {
        let paired = self.paired_among(&grant.computers).await;
        self.edit_commands(|all, _| {
            let p = project(all, id)?;
            let (ids, names): (Vec<InstanceId>, Vec<String>) = paired.into_iter().unzip();
            configure(p, ids, names, grant, kind)
        })
        .await
    }
}

fn configure(
    p: &mut crate::model::Project,
    ids: Vec<InstanceId>,
    names: Vec<String>,
    grant: FileGrant,
    kind: GrantKind,
) -> Result<String, String> {
    let name = &p.name;
    let (builtin, label) = kind.command();
    let push = kind == GrantKind::Push;
    let index = p
        .commands
        .iter()
        .position(|c| !c.deleted && remote_commands::builtin(c) == Some(builtin));
    let added = index.is_none();
    let c = if let Some(i) = index {
        let c = &mut p.commands[i];
        remote_commands::allow(c, &ids, now_ms());
        c
    } else {
        if ids.is_empty() && kind == GrantKind::Compare {
            return Err("Tick a paired computer to let it compare this project.".into());
        }
        if ids.is_empty() && kind == GrantKind::Status {
            return Err("Tick a paired computer to let it check transfer status.".into());
        }
        if ids.is_empty() {
            return Err(if push {
                "Tick a paired computer to let it push files here.".into()
            } else {
                "Tick a paired computer to let it pull this project's files from this one.".into()
            });
        }
        let make = match kind {
            GrantKind::Pull => remote_commands::pull_files,
            GrantKind::Push => remote_commands::push_files,
            GrantKind::Compare => remote_commands::compare_project,
            GrantKind::Status => remote_commands::transfer_status,
        };
        p.commands.push(make(&ids, now_ms()));
        p.commands.last_mut().unwrap()
    };
    c.description = grant
        .description
        .trim()
        .chars()
        .take(crate::command_text::MAX_COMMAND_DESCRIPTION_CHARS)
        .collect();
    if let Some(r) = &mut c.remote {
        r.gated = grant.gated;
    }
    let who = name_list(&names);
    if kind == GrantKind::Compare {
        return Ok(if names.is_empty() {
            format!("No computer may compare {name} now.")
        } else {
            format!("{who} may compare {name}.")
        });
    }
    if kind == GrantKind::Status {
        return Ok(if names.is_empty() {
            format!("No computer may check transfer status for `{name}` now.")
        } else {
            format!("{who} may check transfer status for `{name}`.")
        });
    }
    let ask = they_ask(&names);
    let detail = match (push, names.is_empty(), grant.gated, added) {
        (true, true, _, _) => format!("No computer may use `{label}` for `{name}` now."),
        (false, true, _, _) => {
            format!(
                "No computer copies the files of `{name}` from this one through `{label}` any more."
            )
        }
        (_, false, true, _) => {
            format!("Each use of `{label}` in `{name}` by {who} needs your approval.")
        }
        (true, false, false, _) => {
            format!(
                "Allowed {who} to replace and remove files in `{name}` on this computer through \
                 `{label}`."
            )
        }
        (false, false, false, true) => format!(
            "Added `{label}` to `{name}`. {who} can copy its files from this computer whenever {ask}."
        ),
        (false, false, false, false) => format!(
            "`{label}` of `{name}` is now for {who}, which can copy its files from this computer \
             whenever {ask}."
        ),
    };
    Ok(detail)
}

fn they_ask(names: &[String]) -> &'static str {
    match names.len() {
        1 => "it asks",
        _ => "they ask",
    }
}

/// Why a built-in command isn't `what`: changed, shared, sent out or run
/// as a command with text is. None for any other command.
pub(super) fn not_for(c: &Command, what: Not) -> Option<String> {
    if let Err(why) = not_a_command(c) {
        return Some(why);
    }
    remote_commands::builtin(c)?;
    let label = &c.label;
    if crate::backup::Operation::of(c).is_some() {
        return Some(format!(
            "{label} is a local built-in. Use its button to choose a configuration file."
        ));
    }
    if matches!(
        remote_commands::builtin(c),
        Some(TRANSFER_STATUS | COMPARE_PROJECT)
    ) {
        return Some(format!(
            "`{label}` is built in. Edit it to choose who may check for changes."
        ));
    }
    if remote_commands::builtin(c) == Some(PUSH_FILES) {
        return Some(format!(
            "`{label}` is built in. Edit it to choose who may push, or delete it to stop accepting files."
        ));
    }
    Some(match what {
        Not::Edited => {
            format!("`{label}` is built in and has no text to change. Its Edit says who may pull.")
        }
        Not::Shared => {
            format!("`{label}` is built in and stays on this computer, so it can't be shared.")
        }
        Not::SentOut => {
            format!("`{label}` is built in and stays on this computer. Delete it to end the pulls.")
        }
        Not::Run => format!(
            "`{label}` runs nothing on this computer. It copies this project's files from this \
             computer to the ones ticked for it, when they ask."
        ),
    })
}

#[derive(Clone, Copy)]
pub(super) enum Not {
    Edited,
    Shared,
    SentOut,
    Run,
}
