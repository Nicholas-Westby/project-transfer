//! Built-in transfers on the host. Its user picks the paired computers
//! that can push or pull files separately for each project.

use super::projects::project;
use super::{Core, name_list};
use crate::model::{Command, InstanceId, ProjectId};
use crate::remote_commands::{self, PULL_FILES, PULL_FILES_LABEL, PUSH_FILES, PUSH_FILES_LABEL};
use crate::transfer::projects::now_ms;

impl Core {
    /// Which paired computers may copy the project's files from this one.
    /// A project has the command once: ticking others changes that one.
    pub(super) async fn let_files(
        &self,
        id: ProjectId,
        computers: Vec<InstanceId>,
        push: bool,
    ) -> anyhow::Result<()> {
        let paired = self.paired_among(&computers).await;
        self.edit_commands(|all, _| {
            let p = project(all, id)?;
            let (ids, names): (Vec<InstanceId>, Vec<String>) = paired.into_iter().unzip();
            let name = p.name.clone();
            if push {
                let has = |c: &&mut Command| !c.deleted && remote_commands::builtin(c) == Some(PUSH_FILES);
                if let Some(c) = p.commands.iter_mut().find(has) {
                    remote_commands::allow(c, &ids, now_ms());
                } else if ids.is_empty() {
                    return Err("Tick a paired computer to let it push files here.".into());
                } else {
                    p.commands.push(remote_commands::push_files(&ids, now_ms()));
                }
                return Ok(if names.is_empty() {
                    format!("No computer may use `{PUSH_FILES_LABEL}` for `{name}` now.")
                } else {
                    format!("Allowed {} to replace and remove files in `{name}` through `{PUSH_FILES_LABEL}`.", name_list(&names))
                });
            }
            let has = |c: &&mut Command| !c.deleted && is_pull_files(c);
            let Some(c) = p.commands.iter_mut().find(has) else {
                if ids.is_empty() {
                    return Err(
                        "Tick a paired computer to let it pull this project's files.".into(),
                    );
                }
                p.commands.push(remote_commands::pull_files(&ids, now_ms()));
                return Ok(format!(
                    "Added `{PULL_FILES_LABEL}` to `{name}`. {} can copy its files from this \
                     computer whenever {}.",
                    name_list(&names),
                    they_ask(&names)
                ));
            };
            remote_commands::allow(c, &ids, now_ms());
            Ok(match names.is_empty() {
                true => format!(
                    "No computer copies the files of `{name}` through `{PULL_FILES_LABEL}` \
                     any more."
                ),
                false => format!(
                    "`{PULL_FILES_LABEL}` of `{name}` is now for {}, which can copy its files \
                     whenever {}.",
                    name_list(&names),
                    they_ask(&names)
                ),
            })
        })
        .await
    }
}

fn they_ask(names: &[String]) -> &'static str {
    match names.len() {
        1 => "it asks",
        _ => "they ask",
    }
}

pub(super) fn is_pull_files(c: &Command) -> bool {
    remote_commands::builtin(c) == Some(PULL_FILES)
}

/// Why a built-in command isn't `what`: changed, shared, sent out or run
/// as a command with text is. None for any other command.
pub(super) fn not_for(c: &Command, what: Not) -> Option<String> {
    if c.chain.is_some() {
        return Some("A chain runs locally. Use its own editor and run sheet.".into());
    }
    remote_commands::builtin(c)?;
    let label = &c.label;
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
            "`{label}` runs nothing on this computer. The computers ticked for it use it to \
             copy this project's files."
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
