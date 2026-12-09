//! This computer's own settings: name, Projects folder, theme, ignore list.

use super::watch::how_often;
use super::{Core, lock};
use crate::ignore_rules::{DEFAULT_IGNORES, IgnoreSpec, Matcher, trim};
use crate::model::{ControlApi, InstanceSettings, ListWidth, ProjectId, ProjectSort, ThemeChoice};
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
        Ok(next)
    }

    /// Keeps the transfer the Dock menu offers, the project's place in the
    /// list and its star on its project when `l` gave the project another
    /// id, or failed to before it was saved.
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
        self.ui.update(|s| {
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
        self.ui.info(match theme {
            ThemeChoice::Dark => "Switched to the dark theme.",
            ThemeChoice::Light => "Switched to the light theme.",
            ThemeChoice::System => "The theme now follows the system setting.",
        });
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

    pub(super) async fn set_project_sort(&self, sort: ProjectSort) -> anyhow::Result<()> {
        self.update_settings(|s| s.project_sort = sort).await?;
        Ok(())
    }

    pub(super) async fn set_list_width(&self, width: ListWidth) -> anyhow::Result<()> {
        self.update_settings(|s| s.list_width = width).await?;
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

    /// Saves whether the starred projects are checked for changes and how
    /// often; turned on, it checks them at once.
    pub(super) async fn set_watch(&self, on: bool, every_min: u32) -> anyhow::Result<()> {
        let (was, was_every) = {
            let w = &self.shared.settings.read().await.watch;
            (w.on, w.every_min)
        };
        let every_min = every_min.clamp(1, 24 * 60);
        self.update_settings(|s| {
            s.watch.on = on;
            s.watch.every_min = every_min;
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
        match on && !was {
            true => self.check_all(),
            false => self.reschedule(),
        }
        self.ui.info(match on {
            true => format!(
                "Starred projects are checked for changes {}.",
                how_often(every_min)
            ),
            false => "Starred projects are no longer checked for changes.".into(),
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
            false => self.ui.update(|s| {
                s.changes.checked.remove(&project);
            }),
        }
        Ok(())
    }

    pub(super) async fn set_ignores(
        &self,
        extra: Vec<String>,
        always_include: Vec<String>,
        removed_defaults: Vec<String>,
    ) -> anyhow::Result<()> {
        self.save_ignores(extra, always_include, removed_defaults)
            .await?;
        self.ui
            .info("Updated the ignore list. It applies from the next transfer.");
        Ok(())
    }

    pub(super) async fn add_ignore(&self, pattern: String) -> anyhow::Result<()> {
        let pattern = trim(&pattern).to_string();
        if pattern.is_empty() {
            bail!("Enter a pattern to ignore.");
        }
        let s = self.shared.settings.read().await.clone();
        let (mut extra, mut removed) = (s.extra_ignores, s.removed_default_ignores);
        let done = if removed.contains(&pattern) {
            removed.retain(|r| *r != pattern);
            format!("Turned {pattern} back on in the ignore list.")
        } else if extra.contains(&pattern) || DEFAULT_IGNORES.contains(&pattern.as_str()) {
            self.ui
                .info(format!("{pattern} is already on the ignore list."));
            return Ok(());
        } else {
            extra.push(pattern.clone());
            format!("Added {pattern} to the ignore list.")
        };
        self.save_ignores(extra, s.always_include, removed).await?;
        self.ui.info(done);
        self.compare_again()
    }

    /// Checks the whole list before saving any of it, so a bad pattern
    /// changes nothing.
    async fn save_ignores(
        &self,
        extra: Vec<String>,
        always_include: Vec<String>,
        removed_defaults: Vec<String>,
    ) -> anyhow::Result<()> {
        let clean = |v: Vec<String>| -> Vec<String> {
            v.into_iter()
                .map(|p| trim(&p).to_string())
                .filter(|p| !p.is_empty())
                .collect()
        };
        let mut candidate = self.shared.settings.read().await.clone();
        candidate.extra_ignores = clean(extra);
        candidate.always_include = clean(always_include);
        candidate.removed_default_ignores = clean(removed_defaults);
        if let Err(e) = Matcher::new(&IgnoreSpec::from_settings(&candidate)) {
            bail!("The ignore list was not changed: {e:#}. Fix the pattern and try again.");
        }
        self.update_settings(|s| {
            s.extra_ignores = candidate.extra_ignores;
            s.always_include = candidate.always_include;
            s.removed_default_ignores = candidate.removed_default_ignores;
        })
        .await?;
        Ok(())
    }

    pub(super) fn open_log_folder(&self) -> anyhow::Result<()> {
        let dir = self.shared.store.logs_dir();
        // Linux desktops answer to xdg-open; `open` there is another program,
        // if there is one at all.
        let opener = match crate::model::Os::current() {
            crate::model::Os::Windows => "explorer",
            crate::model::Os::MacOs => "open",
            crate::model::Os::Linux => "xdg-open",
        };
        let mut child = std::process::Command::new(opener)
            .arg(&dir)
            .spawn()
            .with_context(|| format!("Could not open the log folder {}", dir.display()))?;
        // Reaped off the runtime so the opener never lingers as a zombie.
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}
