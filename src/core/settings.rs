//! This computer's own settings: name, Projects folder, theme, list and
//! text size. The ignore list is in `ignore_list`.

use super::watch::how_often;
use super::{Core, lock};
use crate::model::{
    ControlApi, ControlTransfers, InstanceSettings, ListWidth, ProjectId, ProjectSort, TextSize,
    ThemeChoice, project_groups::GroupEdit,
};
use crate::transfer::link::Link;
use anyhow::{Context, bail};
use std::path::PathBuf;
use tracing::warn;

impl Core {
    /// Saves before memory changes, so memory never claims what the disk lacks.
    pub(super) async fn update_settings(
        &self,
        f: impl FnOnce(&mut InstanceSettings),
    ) -> anyhow::Result<InstanceSettings> {
        let mut guard = self.shared.settings.write().await;
        let mut next = guard.clone();
        f(&mut next);
        self.shared
            .store
            .save_instance(&next)
            .context("Could not save the settings")?;
        *guard = next.clone();
        let me = next.clone();
        self.ui.update(|s| s.me = me);
        self.look_again();
        Ok(next)
    }

    /// Keeps the transfer the Dock menu offers, the project's place in the
    /// list, its star and what is proposed for it on its project when `l`
    /// gave the project another id, or failed to before it was saved.
    pub(super) async fn follow_link(&self, l: &Link) {
        let (to_here, from_here) = {
            let all = self.shared.projects.read().await;
            let has = |id| all.iter().any(|p| p.id == id);
            (has(l.to), has(l.from))
        };
        let (now, old) = match (to_here, from_here) {
            (true, _) => (l.to, l.from),
            (false, true) => (l.from, l.to),
            (false, false) => return,
        };
        let follows = |s: &InstanceSettings| {
            s.last_started.is_some_and(|t| t.project == old)
                || s.project_order.contains(&old)
                || s.command_order.contains_key(&old)
                || s.project_groups.of(old).is_some()
                || s.project_ignores.contains_key(&old)
                || s.watch.starred.contains(&old)
        };
        if follows(&*self.shared.settings.read().await) {
            let moved = self.update_settings(|s| {
                // Another transfer may have been confirmed since the read.
                if let Some(t) = &mut s.last_started
                    && t.project == old
                {
                    t.project = now;
                }
                if let Some(list) = s.project_ignores.remove(&old) {
                    s.project_ignores.insert(now, list);
                }
                if let Some(order) = s.command_order.remove(&old) {
                    s.command_order.insert(now, order);
                }
                s.project_groups.follow(old, now);
                let ids = s.project_order.iter_mut().chain(&mut s.watch.starred);
                for id in ids.filter(|id| **id == old) {
                    *id = now;
                }
            });
            if let Err(e) = moved.await {
                warn!(
                    "could not keep the Dock menu, the list order and the star on the project: \
                     {e:#}"
                );
            }
        }
        {
            let mut book = self.proposals.book.lock().await;
            if book.follow_link(old, now) {
                self.keep_or_log(&book);
                self.show_proposals(&book);
            }
        }
        self.runs.follow_link(old, now);
        self.ui.update(|s| {
            s.history.follow_link(old, now);
            if let Some(c) = s.changes.checked.remove(&old) {
                s.changes.checked.insert(now, c);
            }
        });
    }

    pub(super) async fn rename(&self, name: String) -> anyhow::Result<()> {
        let name = name.trim().to_string();
        if name.is_empty() {
            bail!("Enter a name for this computer.");
        }
        // Settings says so in its sheet, before it saves. The title bar's
        // field comes here with what was typed.
        if let Some(why) = crate::plain::refused(&name) {
            bail!(why);
        }
        let n = name.clone();
        self.update_settings(|s| s.name = n).await?;
        if let Some(d) = lock(&self.discovery).as_ref()
            && let Err(e) = d.rename(&name)
        {
            self.ui.warn(format!(
                "Renamed, but could not announce the new name on the network ({e:#}). Paired \
                 computers see it after the next restart."
            ));
        }
        self.ui.info(format!("This computer is now called {name}."));
        Ok(())
    }

    pub(super) async fn set_projects_folder(&self, path: PathBuf) -> anyhow::Result<()> {
        let shown = path.display().to_string();
        self.update_settings(|s| s.projects_folder = path).await?;
        self.ui.info(format!(
            "Projects arriving from other computers now go to {shown}."
        ));
        Ok(())
    }

    pub(super) async fn set_theme(&self, theme: ThemeChoice) -> anyhow::Result<()> {
        self.update_settings(|s| s.theme = theme).await?;
        self.ui.info(theme_said(theme));
        Ok(())
    }

    pub(super) async fn set_control_api(&self, on: bool) -> anyhow::Result<()> {
        let choice = match on {
            true => ControlApi::On,
            false => ControlApi::Off,
        };
        self.update_settings(|s| s.control_api = choice).await?;
        self.apply_control().await;
        self.ui.info(match on {
            true => "Other programs on this computer can use the control API again.",
            false => "Turned the control API off. Other programs can no longer use it.",
        });
        Ok(())
    }

    pub(super) async fn set_control_transfers(&self, on: bool) -> anyhow::Result<()> {
        let choice = match on {
            true => ControlTransfers::On,
            false => ControlTransfers::Off,
        };
        self.update_settings(|s| s.control_transfers = choice)
            .await?;
        // After the setting is saved, so a transfer that claims the place
        // from now on reads it as off.
        if !on {
            self.stop_programs_transfer();
        }
        self.ui.info(match on {
            true => {
                "Programs on this computer can push, pull and compare projects through \
                     the control API again."
            }
            false => {
                "Programs on this computer can no longer push, pull or compare projects \
                      through the control API."
            }
        });
        Ok(())
    }

    pub(super) async fn set_project_sort(&self, sort: ProjectSort) -> anyhow::Result<()> {
        self.update_settings(|s| s.project_sort = sort).await?;
        Ok(())
    }

    pub(super) async fn set_list_width(&self, width: ListWidth) -> anyhow::Result<()> {
        self.update_settings(|s| s.list_width = width).await?;
        Ok(())
    }

    /// No activity line: the window shows the size, and the zoom keys change
    /// it often.
    pub(super) async fn set_text_size(&self, size: TextSize) -> anyhow::Result<()> {
        self.update_settings(|s| s.text_size = size).await?;
        Ok(())
    }

    /// Dragging a project puts the list in manual order, starting from the
    /// order it showed.
    pub(super) async fn set_project_order(&self, order: Vec<ProjectId>) -> anyhow::Result<()> {
        self.update_settings(|s| {
            s.project_order = order;
            s.project_sort = ProjectSort::Manual;
        })
        .await?;
        Ok(())
    }

    /// Makes a change of the project list's groups, which one made
    /// meanwhile can have left without its group.
    pub(super) async fn edit_project_groups(&self, edit: GroupEdit) -> anyhow::Result<()> {
        let mut done = Ok(());
        self.update_settings(|s| done = s.project_groups.apply(edit))
            .await?;
        self.check_new_ones();
        done.map_err(anyhow::Error::msg)
    }

    /// Saves whether projects are checked for changes, how often and which;
    /// turned on, it checks them at once.
    pub(super) async fn set_watch(
        &self,
        on: bool,
        every_min: u32,
        shown_group: bool,
    ) -> anyhow::Result<()> {
        let (was, was_every) = {
            let w = &self.shared.settings.read().await.watch;
            (w.on, w.every_min)
        };
        let every_min = every_min.clamp(1, 24 * 60);
        self.update_settings(|s| {
            s.watch.on = on;
            s.watch.every_min = every_min;
            s.watch.shown_group = shown_group;
        })
        .await?;
        if !on {
            self.stop_checks();
            self.ui.update(|s| s.changes = Default::default());
        } else if every_min != was_every {
            // That time was for the old interval. The loop shows the new
            // one once a transfer or an offline computer lets it.
            self.ui.update(|s| s.changes.next_ms = None);
        }
        self.forget_uncovered();
        match on && !was {
            true => self.check_all(),
            false => self.reschedule(),
        }
        self.check_new_ones();
        let which = match shown_group {
            true => "Projects in the group you show",
            false => "Starred projects",
        };
        self.ui.info(match on {
            true => format!("{which} are checked for changes {}.", how_often(every_min)),
            false => "Projects are no longer checked for changes.".into(),
        });
        Ok(())
    }

    /// Stars `project`, which checks it at once, or takes the star away.
    pub(super) async fn star(&self, project: ProjectId, on: bool) -> anyhow::Result<()> {
        let here = self
            .shared
            .projects
            .read()
            .await
            .iter()
            .any(|p| p.id == project);
        if on && !here {
            bail!("That project is no longer on this computer.");
        }
        self.update_settings(|s| {
            s.watch.starred.retain(|id| *id != project);
            if on {
                s.watch.starred.push(project);
            }
        })
        .await?;
        match on {
            true => self.check_soon(project),
            false => self.forget_uncovered(),
        }
        Ok(())
    }
}

/// What the activity strip says once `theme` is chosen.
pub(super) fn theme_said(theme: ThemeChoice) -> String {
    match theme {
        ThemeChoice::System => "The theme now follows the system setting.".into(),
        _ => format!("Switched to the {} theme.", theme.name().to_lowercase()),
    }
}
