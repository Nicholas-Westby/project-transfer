//! The files that go with a run on this computer: copied in for a run its
//! own user asks for, and sent by a paired computer for one it asks for.
//! Either way they wait in a folder of the run's own (`run_files`), and
//! the command gets paths in it.

use super::Core;
use super::remote_checks::{Allowed, Asker};
use super::state::CommandRun;
use crate::input_types::Files;
use crate::model::{Command, CommandId, InstanceId, Os, ProjectId};
use crate::net::{Refusal, RunFilesRequest};
use crate::protocol::SentFile;
use crate::run_files::{self, Copied, FileInput, Local, Problem, RunFolder};
use crate::units;
use anyhow::{anyhow, bail};
use std::path::PathBuf;
use tokio_util::sync::CancellationToken;

impl Core {
    /// Copies the files its user chose for a run of `cmd` here into a
    /// folder of the run's own, and shows how far it has got. None once
    /// `stop` is cancelled.
    pub(super) async fn files_here(
        &self,
        cmd: CommandId,
        command: &Command,
        chosen: &[(String, Vec<PathBuf>)],
        stop: &CancellationToken,
    ) -> anyhow::Result<Option<RunFolder>> {
        let inputs = run_files::file_inputs(&command.line, &command.input_types);
        let label = &command.label;
        let refused = |p: Vec<Problem>| anyhow!("`{label}` did not run. {}", run_files::said(&p));
        let locals = run_files::gather(&inputs, chosen, Os::current()).map_err(refused)?;
        let folder = self
            .run_files
            .room(&inputs, &announced(&locals), "this computer")
            .map_err(refused)?;
        let total = folder.bytes();
        // Nothing to wait for when no file has a byte in it.
        if total > 0 {
            self.ui.update(|s| {
                if cmd != command.id
                    && let Some(r) = s.command_runs.get_mut(&cmd)
                {
                    r.sending = Some((0, total));
                } else {
                    s.command_runs.insert(cmd, CommandRun::copying(total));
                }
            });
        }
        let (ui, going) = (self.ui.clone(), stop.clone());
        let go_on = move |done| {
            ui.update(|s| {
                if let Some(r) = s.command_runs.get_mut(&cmd)
                    && r.sending.is_some()
                {
                    r.sending = Some((done, total));
                }
            });
            !going.is_cancelled()
        };
        // Copying waits on the disk, which the runtime's threads mustn't. A
        // file under way is copied to its end once stopped, and the folder
        // then goes with the copy, which nothing waits for.
        let copied = tokio::task::spawn_blocking(move || {
            folder.copy_in(&locals, go_on).map(|c| (c, folder))
        });
        let copied = tokio::select! {
            copied = copied => copied,
            () = stop.cancelled() => return Ok(None),
        };
        match copied {
            Ok(Ok((Copied::All, folder))) => Ok(Some(folder)),
            Ok(Ok((Copied::Stopped, _))) => Ok(None),
            Ok(Err(why)) => Err(anyhow!("`{label}` did not run: {why}")),
            Err(e) => Err(anyhow!(
                "`{label}` did not run: copying its files failed ({e})."
            )),
        }
    }

    /// The files its user chose for a run of `cmd` on `peer`, looked at
    /// for the system that computer runs.
    pub(super) fn files_to_send(
        &self,
        peer: InstanceId,
        cmd: CommandId,
        chosen: &[(String, Vec<PathBuf>)],
    ) -> anyhow::Result<Vec<Local>> {
        // Nothing to look at, and whether the command runs is the other
        // computer's to say: what this one was told of it may be old.
        if chosen.iter().all(|(_, files)| files.is_empty()) {
            return Ok(Vec::new());
        }
        let offered = {
            let s = self.ui.lock();
            let all = s.remote_commands.get(&peer);
            all.and_then(|all| all.iter().find(|c| c.id == cmd).cloned())
        };
        let Some(c) = offered else {
            bail!(
                "{} no longer runs that command for this computer.",
                self.peer_name(peer)
            );
        };
        let inputs = run_files::file_inputs(&c.line, &c.input_types);
        run_files::gather(&inputs, chosen, c.os)
            .map_err(|p| anyhow!("`{}` did not run. {}", c.label, run_files::said(&p)))
    }

    /// A paired computer has files for a run: whether they may come, and
    /// where they go. Answered from a task of its own, as the run is.
    pub(super) fn files_for_peer(&self, ask: RunFilesRequest) {
        let core = self.clone();
        tokio::spawn(async move {
            let who = Asker {
                id: ask.peer,
                name: &ask.peer_name,
            };
            let room = core
                .room_for(&who, ask.project, ask.command, &ask.inputs, &ask.files)
                .await;
            if let Err(refusal) = &room {
                let ours = &refusal.ours;
                core.ui
                    .warn(format!("Turned away {}: {ours}", ask.peer_name));
            }
            let _ = ask.reply.send(room.map_err(|r| r.theirs));
        });
    }

    /// Room for the files `sent` for a run, once everything else about the
    /// run is right too: none of them travels for a run that won't start.
    async fn room_for(
        &self,
        who: &Asker<'_>,
        project: ProjectId,
        cmd: CommandId,
        inputs: &[(String, String)],
        sent: &[SentFile],
    ) -> Result<RunFolder, Refusal> {
        let Allowed {
            command,
            cwd,
            me,
            project,
        } = self.allowed(who, project, cmd).await?;
        let wanted = run_files::file_inputs(&command.line, &command.input_types);
        let folder = self
            .run_files
            .room(&wanted, sent, &me)
            .map_err(|p| unfit(&command.label, &p))?;
        self.values_for_run(&command, inputs, Some(&folder), &cwd)?;
        // They can take a while, and room on the disk: how many and how
        // much, never their names, which can say as much as a value can.
        let (n, bytes) = (folder.files().len() as u64, folder.bytes());
        self.ui.info(format!(
            "{} is sending {} ({}) for `{}` in `{project}`.",
            who.name,
            super::net_events::files_word(n),
            units::size(bytes),
            command.label
        ));
        Ok(folder)
    }

    /// Sees that `files`, the folder the files for a run of `command` came
    /// in, still suits it, or makes an empty one when none came.
    pub(super) fn folder_for(
        &self,
        command: &Command,
        inputs: &[(String, String)],
        files: &mut Option<RunFolder>,
        me: &str,
    ) -> Result<(), Refusal> {
        let wanted = run_files::file_inputs(&command.line, &command.input_types);
        let label = &command.label;
        match files {
            Some(folder) if folder.inputs() == wanted => Ok(()),
            Some(_) => Err(Refusal::same(format!(
                "`{label}` changed while its files were sent, so it did not run. Run it again."
            ))),
            None if wanted.is_empty() => Ok(()),
            None => {
                // A new asker always sends the file an input needs.
                let needed = wanted.iter().find(|i| i.takes == Files::One);
                if let Some(input) = typed_instead(&wanted, inputs).or(needed) {
                    return Err(older_asker(label, input, me));
                }
                let folder = self.run_files.room(&wanted, &[], me);
                *files = Some(folder.map_err(|p| unfit(label, &p))?);
                Ok(())
            }
        }
    }
}

/// The files of a run as they are announced.
pub(super) fn announced(locals: &[Local]) -> Vec<SentFile> {
    let each = locals.iter().map(|l| SentFile {
        var: l.var.clone(),
        name: l.name.clone(),
        size: l.size,
    });
    each.collect()
}

/// `inputs` with the paths the command gets for its file inputs in place
/// of what the asker sent for them, which is never read as a path.
pub(super) fn with_files(inputs: &[(String, String)], folder: &RunFolder) -> Vec<(String, String)> {
    let paths = folder.values();
    let mut all: Vec<(String, String)> = inputs
        .iter()
        .filter(|(var, _)| !paths.iter().any(|(v, _)| v == var))
        .cloned()
        .collect();
    all.extend(paths);
    all
}

/// A file input the asker sent text for instead of files: what a version
/// that doesn't send files sends, from the box it shows for the input.
fn typed_instead<'a>(
    wanted: &'a [FileInput],
    inputs: &[(String, String)],
) -> Option<&'a FileInput> {
    let typed = |var: &str| inputs.iter().any(|(v, text)| v == var && !text.is_empty());
    wanted.iter().find(|i| typed(&i.var))
}

fn older_asker(label: &str, input: &FileInput, me: &str) -> Refusal {
    let name = &input.label;
    Refusal {
        theirs: format!(
            "`{label}` on {me} takes files for {name}, and none came with the run. Update \
             Project Transfer on this computer if it is older than the one on {me}, then run \
             the command again with the files."
        ),
        ours: format!(
            "it asked to run `{label}` without the files {name} takes: its copy of Project \
             Transfer may be too old to send them."
        ),
    }
}

fn unfit(label: &str, problems: &[Problem]) -> Refusal {
    Refusal::same(format!(
        "`{label}` did not run. {}",
        run_files::said(problems)
    ))
}
