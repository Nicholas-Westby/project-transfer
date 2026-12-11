//! What a paired computer's request to run a command here must pass, for
//! a run (`remote_host`) and for the files that come first with one
//! (`run_files_here`).

use super::Core;
use super::run_files_here::with_files;
use crate::command_inputs;
use crate::input_types;
use crate::model::{Command, CommandId, InstanceId, ProjectId};
use crate::net::Refusal;
use crate::remote_commands::{self, MAX_INPUT_BYTES};
use crate::run_files::RunFolder;
use std::path::{Path, PathBuf};

impl Core {
    /// The command `who` may run here, and where; or why it may not.
    pub(super) async fn allowed(
        &self,
        who: &Asker<'_>,
        project: ProjectId,
        cmd: CommandId,
    ) -> Result<Allowed, Refusal> {
        let me = self.shared.settings.read().await.name.clone();
        let all = self.shared.projects.read().await;
        // One answer whether it doesn't exist or isn't this computer's to
        // run, so asking around tells nothing about the commands here.
        let Some((p, c)) = remote_commands::to_run(&all, project, cmd, who.id) else {
            return Err(Refusal {
                theirs: format!(
                    "{me} doesn't run that command for this computer. On {me}, edit the \
                     command and tick this computer under Remote runs."
                ),
                ours: "it asked to run a command you don't run for it. Tick it under Remote \
                       runs in that command's editor if you meant to."
                    .into(),
            });
        };
        let label = &c.label;
        // Asked for as a run by a version that doesn't know it copies
        // files: a newer one pulls instead (`net::offer`).
        if remote_commands::builtin(c).is_some() {
            return Err(Refusal {
                theirs: format!(
                    "`{label}` on {me} copies files and runs nothing. Update Project Transfer \
                     on this computer to use it."
                ),
                ours: format!(
                    "it asked to run `{label}`, which copies files and runs nothing. Its \
                     version of Project Transfer is older: update it there."
                ),
            });
        }
        let primary = p.folders.iter().find(|f| f.id == p.primary);
        let Some(cwd) = primary.and_then(|f| f.local_path.clone()) else {
            return Err(Refusal {
                theirs: format!(
                    "`{label}` can't run on {me} yet: the primary folder of `{}` isn't set up \
                     there.",
                    p.name
                ),
                ours: format!(
                    "it asked to run `{label}`, but `{}` has no primary folder on this \
                     computer. Choose one, then it can.",
                    p.name
                ),
            });
        };
        Ok(Allowed {
            command: c.clone(),
            project: p.name.clone(),
            cwd,
            me,
        })
    }

    /// The values `command` runs with: those sent for its inputs, and the
    /// paths of its files in `files`.
    pub(super) fn values_for_run(
        &self,
        command: &Command,
        inputs: &[(String, String)],
        files: Option<&RunFolder>,
        cwd: &Path,
    ) -> Result<Vec<(String, String)>, Refusal> {
        let label = &command.label;
        if let Some((var, _)) = inputs.iter().find(|(_, v)| v.len() > MAX_INPUT_BYTES) {
            let name = var.strip_prefix(command_inputs::PREFIX).unwrap_or(var);
            return Err(Refusal::same(format!(
                "`{label}` did not run: the value for {name} is over 16 KiB."
            )));
        }
        let given = match files {
            Some(folder) => with_files(inputs, folder),
            None => inputs.to_vec(),
        };
        let env = command_inputs::values_for(&command.line, &given).map_err(|missing| {
            Refusal::same(format!(
                "`{label}` did not run: it needs a value for {}.",
                missing.label
            ))
        })?;
        // The asking computer checks too, to say so sooner; only this
        // check decides, from this computer's own copy of the types.
        let types = &command.input_types;
        if let Some(why) = input_types::refusal(types, &command.line, &env, Some(cwd)) {
            return Err(Refusal::same(format!("`{label}` did not run: {why}")));
        }
        Ok(env)
    }
}

/// The paired computer asking.
pub(super) struct Asker<'a> {
    pub(super) id: InstanceId,
    pub(super) name: &'a str,
}

/// A command a paired computer may run here.
pub(super) struct Allowed {
    pub(super) command: Command,
    /// The name of its project.
    pub(super) project: String,
    /// Where it runs: the project's primary folder.
    pub(super) cwd: PathBuf,
    /// This computer's name, for what the asker is told.
    pub(super) me: String,
}
