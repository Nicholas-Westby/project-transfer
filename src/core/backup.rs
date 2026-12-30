//! The local UI uses the same archive as the command line. Never run
//! configuration commands through a peer or a chain.
use super::{Core, RunStatus, projects::project};
use crate::backup::{self, Archive, Operation};
use crate::model::{CommandId, ProjectId};
use crate::transfer::projects::now_ms;
use std::path::Path;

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
        let prefs = self.shared.settings.read().await.clone();
        let peers = self.shared.peers.read().await.clone();
        let saved = {
            // Read both under the same locks as update_commands.
            let projects = self.shared.projects.read().await;
            let library = self.shared.shared_commands.read().await;
            let secrets = super::lock(&self.shared.secrets).clone();
            let (projects, library) = (projects.clone(), library.clone());
            Archive::capture(prefs, projects, library, secrets, &peers, settings)
        };
        saved.export(&self.shared.store, path)?;
        self.ui.info(format!(
            "Saved all project configuration and commands to {}.",
            path.display()
        ));
        Ok(())
    }

    /// Whether something goes on that a restore, which closes the app, would
    /// cut short.
    pub(super) fn at_work(&self) -> bool {
        let s = self.ui.lock();
        let mut runs = s.command_runs.values().chain(s.remote_runs.values());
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
