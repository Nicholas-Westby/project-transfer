//! What accepting an item of a proposal changes in this computer's
//! settings alone: its command groups and a project's own ignore rules.
//! No script, grant or file changes with them. Each holds the projects
//! still through the comparison with what the sheet showed and the write,
//! permission checks included.

use super::Core;
use super::proposed_decide::CHANGED;
use crate::model::groups::{self, Row};
use crate::model::{CommandId, InstanceSettings, Project, ProjectId, TakeProposals};
use crate::proposals::{self, Received, State, group_here, ignores};

impl Core {
    pub(super) async fn accept_groups(
        &self,
        r: &Received,
        at: usize,
        shown: &str,
    ) -> Result<State, String> {
        let projects = self.shared.projects.read().await;
        let id = r.items[at].project;
        self.accept_in_settings(|s| {
            let review = proposals::groups::review(r, at, &projects, s)?;
            if let Some(why) = review.waits() {
                return Err(why);
            }
            if review.hash != shown {
                return Err(CHANGED.into());
            }
            s.command_order.insert(id, review.order);
            Ok(())
        })
        .await?;
        let said = format!("Updated command groups as {} proposed.", r.from_name);
        self.ui.info(said);
        Ok(State::Applied)
    }

    /// Saves the rules the sheet showed, but for the lines at `without`,
    /// which this computer's user unticked.
    pub(super) async fn accept_ignores(
        &self,
        r: &Received,
        at: usize,
        shown: &str,
        without: &[usize],
    ) -> Result<State, String> {
        let projects = self.shared.projects.read().await;
        let item = &r.items[at];
        let p = projects
            .iter()
            .find(|p| p.id == item.project)
            .ok_or("This project is gone. Reject the ignore rules.")?;
        self.accept_in_settings(|s| {
            let review = ignores::review(p, item, without, s)?;
            if review.hash != shown {
                return Err(CHANGED.into());
            }
            if let Some(why) = review.nothing() {
                return Err(why);
            }
            match review.list.is_empty() {
                true => s.project_ignores.remove(&p.id),
                false => s.project_ignores.insert(p.id, review.list),
            };
            Ok(())
        })
        .await?;
        self.check_soon(p.id);
        self.ui.info(format!(
            "Updated the ignore list for `{}`, as {} proposed.",
            p.name, r.from_name
        ));
        Ok(State::Applied)
    }

    /// Runs `change` on the settings and saves what it made of them, unless
    /// it says why it can't or proposals were turned off meanwhile.
    async fn accept_in_settings(
        &self,
        change: impl FnOnce(&mut InstanceSettings) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut done = Err(CHANGED.to_string());
        self.update_settings(|s| {
            if s.proposals == TakeProposals::On {
                let mut next = s.clone();
                done = change(&mut next).map(|()| *s = next);
            }
        })
        .await
        .map_err(|e| format!("{e:#}"))?;
        done
    }

    /// Puts the row of `command`, which `project` just got, in the group
    /// that `way` names, made with the ones it is in where they aren't
    /// there. The command is saved by then, and stays where it is should
    /// the settings not save.
    pub(super) async fn put_in_group(&self, project: ProjectId, command: CommandId, way: &str) {
        let rows = {
            let projects = self.shared.projects.read().await;
            let found = projects.iter().find(|p| p.id == project);
            found.map(live_rows).unwrap_or_default()
        };
        let mut done = false;
        let saved = self
            .update_settings(|s| {
                let mut order = s.command_order.get(&project).cloned().unwrap_or_default();
                order.include(&rows);
                let (way, _) = group_here(&order.groups, way);
                let made = groups::make(&mut order, &way);
                // A layout that isn't valid can't be edited or backed up.
                if let (Ok((at, _)), true) = (made, order.valid()) {
                    order.move_to(Row::Here(command), at);
                    s.command_order.insert(project, order);
                    done = true;
                }
            })
            .await;
        if !done || saved.is_err() {
            self.ui.warn(format!(
                "The new command was saved, and could not be put in the group “{way}”. Organize \
                 moves it there."
            ));
        }
    }
}

fn live_rows(p: &Project) -> Vec<Row> {
    let live = p.commands.iter().filter(|c| !c.deleted);
    live.map(|c| Row::Here(c.id)).collect()
}
