//! Who may run what here: ticking paired computers for a command, and
//! taking a command back from one, which ends what it has under way.

use super::chain_save::not_a_command;
use super::commands::live_command;
use super::projects::project;
use super::pull_files::{Not, not_for};
use super::{Core, name_list};
use crate::model::{CommandId, InstanceId, ProjectId};
use crate::remote_commands;
use crate::transfer::projects::now_ms;
use tracing::info;

impl Core {
    /// Which paired computers may run the command here whenever they ask.
    pub(super) async fn allow_remote_runs(
        &self,
        id: ProjectId,
        cmd: CommandId,
        computers: Vec<InstanceId>,
    ) -> anyhow::Result<()> {
        let paired = self.paired_among(&computers).await;
        self.edit_commands(|all, _| {
            let c = live_command(project(all, id)?, cmd)?;
            not_a_command(c)?;
            if crate::backup::Operation::of(c).is_some() {
                return Err(
                    "Only you can back up and restore this computer's configuration.".into(),
                );
            }
            if remote_commands::Continuous::of(c).is_some() {
                return Err(format!("Only you can start `{}`.", c.label));
            }
            let (ids, names): (Vec<InstanceId>, Vec<String>) = paired.into_iter().unzip();
            remote_commands::allow(c, &ids, now_ms());
            let label = &c.label;
            Ok(match (names.is_empty(), remote_commands::kept_here(c)) {
                (false, _) => format!("`{label}` now {}", runs_for(&names)),
                (true, true) => format!(
                    "`{label}` no longer runs for other computers. It still stays on this \
                     computer."
                ),
                (true, false) => format!("`{label}` runs for no other computer."),
            })
        })
        .await?;
        self.stop_runs_taken_back().await;
        Ok(())
    }

    /// Sends the command out with its project again, for nobody to run
    /// here. Asked for by name: unticking a computer never does this.
    pub(super) async fn let_command_travel(
        &self,
        id: ProjectId,
        cmd: CommandId,
    ) -> anyhow::Result<()> {
        self.edit_commands(|all, _| {
            let p = project(all, id)?;
            let name = p.name.clone();
            let c = live_command(p, cmd)?;
            if let Some(why) = not_for(c, Not::SentOut) {
                return Err(why);
            }
            if !c.local().empty() || c.linked_to.is_some() {
                return Err(
                    "Unlink the command and remove private settings before sending it.".into(),
                );
            }
            remote_commands::let_travel(c, now_ms());
            Ok(format!(
                "`{}` travels with `{name}` again: the next transfer sends it to the other \
                 computers.",
                c.label
            ))
        })
        .await?;
        self.stop_runs_taken_back().await;
        Ok(())
    }

    /// The paired computers among `computers`, with their names. The rest
    /// are left out: nothing could ask as one.
    pub(super) async fn paired_among(&self, computers: &[InstanceId]) -> Vec<(InstanceId, String)> {
        let peers = self.shared.peers.read().await;
        let ticked = peers.iter().filter(|p| computers.contains(&p.id));
        ticked.map(|p| (p.id, p.name.clone())).collect()
    }

    /// Stops what runs for a computer that may no longer ask for it. Its
    /// user unticked or unpaired it, or deleted the command, to take the
    /// command back, and a run under way could go on printing for it.
    pub(super) async fn stop_runs_taken_back(&self) {
        // No run starts meanwhile: one about to would be missed here, and
        // has not yet read that it may not.
        let _starting = self.shared.starts.gate.lock().await;
        let all = self.shared.projects.read().await;
        for (cmd, who) in self.runs.asked() {
            let command = all
                .iter()
                .find(|p| p.id == who.project)
                .and_then(|p| p.commands.iter().find(|c| c.id == cmd));
            if !command.is_some_and(|c| remote_commands::ticked(c, who.id)) {
                info!("stopping a command whose asker may no longer run it");
                self.runs.stop(cmd);
            }
        }
    }
}

/// "runs for A and B whenever they ask, and stays on this computer."
pub(super) fn runs_for(names: &[String]) -> String {
    let ask = match names.len() {
        1 => "it asks",
        _ => "they ask",
    };
    format!(
        "runs for {} whenever {ask}, and stays on this computer.",
        name_list(names)
    )
}
