//! The local UI uses the same archive as the command line. No peer runs a
//! configuration command. A chain can make a backup, in this computer's data
//! folder alone (`chain_built_in`), and never restores one.
use super::{Core, RunStatus, projects::project};
use crate::backup::{self, Archive, Operation};
use crate::model::{CommandId, ProjectId};
use crate::transfer::projects::now_ms;
use anyhow::Context;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

impl Core {
    pub(super) async fn run_configuration(
        &self,
        p: ProjectId,
        command: CommandId,
        op: Operation,
        path: &Path,
        settings: bool,
    ) -> anyhow::Result<()> {
        let mut run =
            super::PastRun::new(p, crate::model::groups::Row::Here(command), "You".into());
        if let Some(name) = path.file_name() {
            run.parameter("File", &name.to_string_lossy());
        }
        run.parameter("Include settings", if settings { "Yes" } else { "No" });
        let record = run.track_now(&self.ui);
        let result = match op {
            Operation::Backup => self.backup(path, settings).await,
            Operation::Restore => self.restore(path, settings),
        };
        match &result {
            Ok(()) => record.finish(super::Outcome::Completed),
            Err(e) => record.ended(&RunStatus::Failed(format!("{e:#}"))),
        }
        result
    }

    pub(super) async fn backup(&self, path: &Path, settings: bool) -> anyhow::Result<()> {
        let saved = self.captured(settings).await;
        saved.export(&self.shared.store, path)?;
        self.ui.info(format!(
            "Saved all project configuration and commands to {}.",
            path.display()
        ));
        Ok(())
    }

    /// How everything is set up now, with the settings where `settings`
    /// says so.
    async fn captured(&self, settings: bool) -> Archive {
        let prefs = self.shared.settings.read().await.clone();
        let peers = self.shared.peers.read().await.clone();
        // Read both under the same locks as update_commands.
        let projects = self.shared.projects.read().await;
        let library = self.shared.shared_commands.read().await;
        let secrets = super::lock(&self.shared.secrets).clone();
        let (projects, library) = (projects.clone(), library.clone());
        Archive::capture(prefs, projects, library, secrets, &peers, settings)
    }

    /// Makes a backup in the data folder, which only its user can read, as
    /// nobody is there to choose a place while a chain runs. The newest of
    /// these stay. Returns the file.
    pub(super) async fn back_up_for_chain(&self) -> anyhow::Result<PathBuf> {
        /// Two chains that are at it at once would take one name.
        static TURN: Mutex<()> = Mutex::new(());
        let folder = self.shared.store.root().join("backups");
        std::fs::create_dir_all(&folder)
            .with_context(|| format!("Could not create {}", folder.display()))?;
        let now = self.captured(true).await;
        let _turn = super::lock(&TURN);
        let path = backup::new_file(&folder);
        now.kept(&path)?;
        drop_old(&folder, BACKUPS);
        Ok(path)
    }

    /// Whether something goes on that a restore, which closes the app, would
    /// cut short.
    pub(super) fn at_work(&self) -> bool {
        let s = self.ui.lock();
        // One that waits for a change loses nothing, and the next start says
        // that it stopped.
        let here = s.command_runs.iter().filter(|(id, _)| !s.only_waits(**id));
        let mut runs = here.map(|(_, r)| r).chain(s.remote_runs.values());
        s.transfer.busy()
            || runs.any(|r| r.status == RunStatus::Running)
            || !s.approvals.is_empty()
            || self.shared.writers.busy()
    }

    pub(super) fn restore(&self, path: &Path, settings: bool) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.at_work(),
            "Finish or stop active transfers and commands and answer approval requests before restoring."
        );
        backup::stage(&self.shared.store, path, settings)?;
        self.ui.update(|s| s.restore_on_restart = true);
        Ok(())
    }

    pub(super) async fn configuration_command(
        &self,
        id: ProjectId,
        editing: Option<CommandId>,
        op: Operation,
        description: String,
    ) -> anyhow::Result<()> {
        self.edit_commands(|all, _| {
            let p = project(all, id)?;
            let found = p
                .commands
                .iter_mut()
                .find(|c| !c.deleted && Operation::of(c) == Some(op));
            let label = op.label();
            let c = match (editing, found) {
                (None, None) => {
                    p.commands
                        .push(crate::remote_commands::configuration(op, now_ms()));
                    p.commands.last_mut().unwrap()
                }
                (Some(id), Some(c)) if id == c.id => c,
                (None, Some(_)) => {
                    return Err(format!(
                        "This project already has {label}. Choose Edit on its row."
                    ));
                }
                _ => return Err(format!("{label} was deleted. Add it again.")),
            };
            c.description = if description.trim().is_empty() {
                op.description().into()
            } else {
                description
                    .trim()
                    .chars()
                    .take(crate::command_text::MAX_COMMAND_DESCRIPTION_CHARS)
                    .collect()
            };
            Ok(format!("Saved {label} in {}.", p.name))
        })
        .await
    }
}

/// How many of the backups that chains made are kept.
const BACKUPS: usize = 10;

/// Removes all but the newest `keep` backups in `folder`, by when each was
/// written. Anything else there isn't one, and stays.
fn drop_old(folder: &Path, keep: usize) {
    let Ok(found) = std::fs::read_dir(folder) else {
        return;
    };
    let mut backups: Vec<_> = found
        .flatten()
        .filter(|f| backup::is_named_by_day(&f.file_name().to_string_lossy()))
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
        .collect();
    backups.sort_by_key(|(written, _)| std::cmp::Reverse(*written));
    for (_, path) in backups.into_iter().skip(keep) {
        if let Err(e) = std::fs::remove_file(&path) {
            tracing::warn!("could not remove the old backup {}: {e}", path.display());
        }
    }
}

#[cfg(test)]
#[path = "backup_kept_tests.rs"]
mod tests;
