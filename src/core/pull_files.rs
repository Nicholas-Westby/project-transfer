//! Built-in transfers on the host. Its user picks the paired computers
//! that can push or pull files separately for each project.

use super::chain_save::not_a_command;
use super::projects::project;
use super::{Core, name_list};
use crate::model::{Command, InstanceId, Peer, ProjectId};
use crate::remote_commands::{self, PULL_FILES, PULL_FILES_LABEL, PUSH_FILES, PUSH_FILES_LABEL};
use crate::remote_commands::{
    COMPARE_PROJECT, COMPARE_PROJECT_LABEL, ENVIRONMENT, ENVIRONMENT_LABEL, TRANSFER_STATUS,
    TRANSFER_STATUS_LABEL, may_anyway, runs_app,
};
use crate::transfer::projects::now_ms;

#[derive(Default, Clone, Debug, PartialEq)]
pub struct FileGrant {
    pub computers: Vec<InstanceId>,
    pub description: String,
    pub gated: bool,
    /// For what only reads. Transfers have several independent grants.
    pub minimum_s: Option<std::num::NonZeroU32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum GrantKind {
    Pull,
    Push,
    Status,
    Compare,
    Environment,
}

impl GrantKind {
    /// What the command that gives it is stored as, and its name.
    pub(crate) fn command(self) -> (&'static str, &'static str) {
        match self {
            GrantKind::Pull => (PULL_FILES, PULL_FILES_LABEL),
            GrantKind::Push => (PUSH_FILES, PUSH_FILES_LABEL),
            GrantKind::Compare => (COMPARE_PROJECT, COMPARE_PROJECT_LABEL),
            GrantKind::Status => (TRANSFER_STATUS, TRANSFER_STATUS_LABEL),
            GrantKind::Environment => (ENVIRONMENT, ENVIRONMENT_LABEL),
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
        // One that isn't paired is left out: nothing could ask as it.
        let paired = self.shared.peers.read().await.clone();
        let ticked = |p: &Peer| grant.computers.contains(&p.id);
        let ticked: Vec<Peer> = paired.into_iter().filter(ticked).collect();
        self.edit_commands(|all, _| configure(project(all, id)?, &ticked, grant, kind))
            .await
    }
}

fn configure(
    p: &mut crate::model::Project,
    ticked: &[Peer],
    grant: FileGrant,
    kind: GrantKind,
) -> Result<String, String> {
    let ids: Vec<InstanceId> = ticked.iter().map(|p| p.id).collect();
    let names: Vec<String> = ticked.iter().map(|p| p.name.clone()).collect();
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
        // Its user can run Environment, for whoever else that is.
        if ids.is_empty() && kind != GrantKind::Environment {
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
            GrantKind::Environment => remote_commands::environment,
        };
        p.commands.push(make(&ids, now_ms()));
        p.commands.last_mut().unwrap()
    };
    if !matches!(kind, GrantKind::Pull | GrantKind::Push) {
        c.minimum_s = grant.minimum_s;
    }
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
    if kind == GrantKind::Environment {
        let runs = match (names.is_empty(), grant.gated) {
            (true, _) => "Only you can run it.".into(),
            (_, true) => format!("Each run by {who} needs your approval."),
            _ => format!("{who} can run it whenever {ask}."),
        };
        let done = if added { "Added" } else { "Saved" };
        return Ok(format!("{done} `{label}` in `{name}`. {runs}"));
    }
    let detail = match (push, names.is_empty(), grant.gated, added) {
        (true, true, _, _) => format!("No computer may use `{label}` for `{name}` now."),
        (false, true, _, _) => {
            format!(
                "No computer copies the files of `{name}` from this one through `{label}` any more."
            )
        }
        (_, false, true, _) => {
            let named = |anyway| -> Vec<String> {
                let may = |p: &&Peer| may_anyway(p.allows, builtin) == anyway;
                ticked.iter().filter(may).map(|p| p.name.clone()).collect()
            };
            let (waits, anyway) = (named(false), named(true));
            let mut said = match waits.is_empty() {
                true => format!("Saved `{label}` for `{name}`."),
                false => {
                    let who = name_list(&waits);
                    format!("Each use of `{label}` in `{name}` by {who} needs your approval.")
                }
            };
            if !anyway.is_empty() {
                said += &format!(" {}.", remote_commands::anyway(&anyway, builtin));
            }
            said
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
    if runs_app(c) && matches!(what, Not::Run) {
        return None;
    }
    let label = &c.label;
    if crate::backup::Operation::of(c).is_some() {
        return Some(format!(
            "{label} is a local built-in. Use its button to choose a configuration file."
        ));
    }
    if remote_commands::Continuous::of(c).is_some() {
        return Some(format!(
            "`{label}` is built in and stays on this computer. Edit it to choose its computer."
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
        Not::Edited if runs_app(c) => {
            format!(
                "`{label}` is built in and has no text to change. Its Edit says who may run it."
            )
        }
        Not::SentOut if runs_app(c) => {
            format!("`{label}` is built in and stays on this computer.")
        }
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
