//! What every edit of commands goes through: it keeps linked commands in
//! step with their shared command, saves, and shows and says what was done.

use super::Core;
use super::projects::Edit;
use crate::model::{InstanceSettings, Project, ProjectId, SharedCommand, groups::Fold};
use crate::transfer::commands::update_commands;

impl Core {
    /// Applies `f`, saves, refreshes the UI and records `f`'s sentence.
    pub(super) async fn edit_commands(
        &self,
        f: impl FnOnce(&mut Vec<Project>, &mut Vec<SharedCommand>) -> Edit<String>,
    ) -> anyhow::Result<()> {
        let mut grew = Vec::new();
        self.edit_in_place(|all, library| {
            let had: Vec<usize> = all.iter().map(|p| p.commands.len()).collect();
            let said = f(all, library)?;
            let more = all
                .iter()
                .zip(had)
                .filter(|(p, had)| p.commands.len() > *had);
            grew = more.map(|(p, _)| p.id).collect();
            Ok(said)
        })
        .await?;
        self.open_ungrouped(&grew).await
    }

    /// `edit_commands` that leaves the groups folded as they are.
    pub(super) async fn edit_in_place(
        &self,
        f: impl FnOnce(&mut Vec<Project>, &mut Vec<SharedCommand>) -> Edit<String>,
    ) -> anyhow::Result<()> {
        let text = update_commands(&self.shared, f).await?;
        self.sync_projects().await;
        self.ui.info(text);
        Ok(())
    }

    /// A row that its user adds goes to **Ungrouped**, which opens for it:
    /// folded, it would show nothing of what they just made.
    async fn open_ungrouped(&self, projects: &[ProjectId]) -> anyhow::Result<()> {
        let shut: Vec<_> = {
            let me = &self.ui.lock().me;
            let folded = |id: &&ProjectId| me.command_order.get(id).is_some_and(|o| o.loose_folded);
            projects.iter().filter(folded).collect()
        };
        if shut.is_empty() {
            return Ok(());
        }
        let open = |s: &mut InstanceSettings| {
            for id in shut {
                if let Some(order) = s.command_order.get_mut(id) {
                    order.fold(&Fold::Ungrouped, false);
                }
            }
        };
        self.update_settings(open).await.map(drop)
    }
}
