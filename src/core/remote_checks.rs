//! What a paired computer's request to run a command here must pass, for
//! a run (`remote_host`) and for the files that come first with one
//! (`run_files_here`).

use super::Core;
use super::launch::folder_for;
use super::run_files_here::with_files;
use crate::chain::{Chain, Ready};
use crate::command_inputs;
use crate::input_types;
use crate::model::{Command, InstanceId, Project};
use crate::net::Refusal;
use crate::protocol::RunOf;
use crate::remote_commands::{self, MAX_INPUT_BYTES};
use crate::run_files::{self, FileInput, RunFolder};
use std::path::{Path, PathBuf};

impl Core {
    /// The command or the chain `who` may run here, and where; or why it
    /// may not.
    pub(super) async fn allowed(&self, who: &Asker<'_>, run: &RunOf) -> Result<Allowed, Refusal> {
        let me = self.shared.settings.read().await.name.clone();
        let all = self.shared.projects.read().await;
        // One answer whether it doesn't exist or isn't this computer's to
        // run, so asking around tells nothing about the commands here.
        let found = remote_commands::to_run(&all, run.project, run.command, who.id);
        let Some((p, c)) = found else {
            return Err(Refusal {
                theirs: format!(
                    "{me} doesn't run that command for this computer. On {me}, edit the \
                     command and tick this computer under Remote runs."
                ),
                ours: Some(
                    "it asked to run a command you don't run for it. Tick it under Remote \
                       runs in that command's editor if you meant to."
                        .into(),
                ),
            });
        };
        let label = &c.label;
        // Asked for as a run by a version that doesn't know it copies
        // files: a newer one pulls instead (`net::offer`).
        if matches!(
            remote_commands::builtin(c),
            Some(remote_commands::TRANSFER_STATUS | remote_commands::COMPARE_PROJECT)
        ) {
            return Err(Refusal::same(
                "This command uses a separate read-only check. Update Project Transfer and try again.",
            ));
        }
        if remote_commands::builtin(c).is_some() && !remote_commands::runs_app(c) {
            return Err(Refusal {
                theirs: format!(
                    "`{label}` on {me} copies files and runs nothing. Update Project Transfer \
                     on this computer to use it."
                ),
                ours: Some(format!(
                    "it asked to run `{label}`, which copies files and runs nothing. Its \
                     version of Project Transfer is older: update it there."
                )),
            });
        }
        self.shared.starts.check(p.id, c).map_err(Refusal::same)?;
        let steps = match &c.chain {
            None => None,
            Some(chain) => Some(chain.filled(&all, p).map_err(Refusal::same)?),
        };
        // What runs is what its asker looked over, every step of it that
        // it gets to read.
        let stamp = c
            .chain
            .as_ref()
            .and_then(|c| c.remote_outline(&all, p).ok());
        if stamp.map(|o| o.stamp) != run.chain {
            return Err(Refusal {
                theirs: format!(
                    "`{label}` changed on {me}, so it did not run. Look it over as it is now, \
                     then run it again."
                ),
                ours: Some(format!(
                    "it asked to run `{label}` as it was before it changed."
                )),
            });
        }
        let cwd = folder_for(p, c);
        let unplaced = match cwd {
            Some(_) => steps.as_ref().and_then(unplaced),
            None => Some(p.name.as_str()),
        };
        if let Some(name) = unplaced {
            return Err(Refusal {
                theirs: format!(
                    "`{label}` can't run on {me} yet: the primary folder of `{name}` isn't set \
                     up there."
                ),
                ours: Some(format!(
                    "it asked to run `{label}`, but `{name}` has no primary folder on this \
                     computer. Choose one, then it can."
                )),
            });
        }
        Ok(Allowed {
            command: c.clone(),
            project: p.clone(),
            cwd: cwd.unwrap_or_default(),
            steps,
            me,
        })
    }
}

/// The other project that a step of the chain runs in and that has no
/// folder for that here, if there is one.
fn unplaced(steps: &Chain<Ready>) -> Option<&str> {
    let steps = steps.numbered().into_iter().map(|(_, s)| &s.command);
    let mut unplaced = steps.filter(|r| r.folder.is_none());
    unplaced.find_map(|r| r.from.as_deref())
}

impl Allowed {
    /// The values it runs with: those sent for its inputs, and the paths
    /// of its files in `files`. None for a chain, whose steps each get
    /// theirs as they start; all of them are checked here, as nothing
    /// starts with a value that a later step can't take.
    pub(super) fn values(
        &self,
        inputs: &[(String, String)],
        files: Option<&RunFolder>,
    ) -> Result<Option<Vec<(String, String)>>, Refusal> {
        let label = &self.command.label;
        let given = match files {
            Some(folder) => with_files(inputs, folder),
            None => inputs.to_vec(),
        };
        let Some(steps) = &self.steps else {
            let env = values_for(&self.command, &given, &self.cwd);
            let refused = |why| Refusal::same(format!("`{label}` did not run: {why}"));
            return env.map(Some).map_err(refused);
        };
        for ((number, step), args) in steps.numbered().iter().zip(steps.args(&given, None)) {
            let (c, folder) = (&step.command.command, step.command.folder.as_ref());
            if let Err(why) = values_for(c, &args.values, folder.unwrap_or(&self.cwd)) {
                let name = step.command.title();
                return Err(Refusal::same(format!(
                    "`{label}` did not run. Step {number}, `{name}`: {why}"
                )));
            }
        }
        Ok(None)
    }

    /// Its inputs that take files, or those of every step of a chain.
    pub(super) fn file_inputs(&self) -> Vec<FileInput> {
        match &self.steps {
            Some(steps) => steps.shown().file_inputs(),
            None => run_files::file_inputs(&self.command.line, &self.command.input_types),
        }
    }
}

/// What `command` runs with, or why it can't run with what was `given`.
fn values_for(
    command: &Command,
    given: &[(String, String)],
    cwd: &Path,
) -> Result<Vec<(String, String)>, String> {
    if let Some((var, _)) = given.iter().find(|(_, v)| v.len() > MAX_INPUT_BYTES) {
        let name = var.strip_prefix(command_inputs::PREFIX).unwrap_or(var);
        return Err(format!("the value for {name} is over 16 KiB."));
    }
    let env = command_inputs::values_for(&command.line, given)
        .map_err(|missing| format!("it needs a value for {}.", missing.label))?;
    // Another computer chose these, so what this system would hand a
    // program in pieces is turned away, whatever the types take.
    let afar = input_types::from_afar(&command.input_types, &command.line, given, Some(cwd));
    if let Some(why) = afar {
        return Err(why);
    }
    // The asking computer checks too, to say so sooner; only this check
    // decides, from this computer's own copy of the types.
    match input_types::refusal(&command.input_types, &command.line, &env, Some(cwd)) {
        Some(why) => Err(why),
        None => Ok(env),
    }
}

/// The paired computer asking.
pub(super) struct Asker<'a> {
    pub(super) id: InstanceId,
    pub(super) name: &'a str,
}

/// A command or a chain that a paired computer may run here.
pub(super) struct Allowed {
    pub(super) command: Command,
    /// For a chain, its steps with the commands as they are now.
    pub(super) steps: Option<Chain<Ready>>,
    pub(super) project: Project,
    /// Where it runs (`launch::folder_for`). A step of another project has
    /// its own.
    pub(super) cwd: PathBuf,
    /// This computer's name, for what the asker is told.
    pub(super) me: String,
}
