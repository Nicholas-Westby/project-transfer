//! File history is local. No remote command or control API route can read it.
use super::Core;
use crate::recovery::{Listing, Preferences};
use anyhow::{Context, ensure};
use std::path::PathBuf;
use std::sync::Arc;

type Restore = (u64, Option<PathBuf>);

impl Core {
    pub(super) async fn set_recovery(&self, prefs: Preferences) -> anyhow::Result<()> {
        ensure!(
            prefs.limit_mb > 0,
            "Enter a recovery limit of at least 1 MB."
        );
        self.update_settings(|s| s.recovery = prefs).await?;
        let history = self.shared.store.recovery.clone();
        tokio::task::spawn_blocking(move || history.configure(prefs))
            .await?
            .context("Could not resize recovery history. Check the data folder and try again.")?;
        Ok(())
    }

    pub(super) fn recovery_action(
        &self,
        restore: Option<Restore>,
        clear: bool,
    ) -> anyhow::Result<()> {
        {
            let mut state = self.ui.lock();
            if state.recovery_busy {
                return Ok(());
            }
            state.recovery_busy = true;
            state.recovery_note = None;
        }
        let core = self.clone();
        tokio::spawn(async move {
            let projects = core.shared.projects.read().await.clone();
            let saved = core.clone();
            let result =
                tokio::task::spawn_blocking(move || saved.recover(&projects, restore, clear))
                    .await
                    .map_err(anyhow::Error::from)
                    .and_then(|r| r);
            core.ui.update(|s| {
                s.recovery_busy = false;
                match result {
                    Ok((list, note)) => {
                        s.recovery = Some(Arc::new(list));
                        s.recovery_note = note.map(Ok);
                    }
                    Err(e) => s.recovery_note = Some(Err(format!("{e:#}"))),
                }
            });
        });
        Ok(())
    }

    fn recover(
        &self,
        projects: &[crate::model::Project],
        restore: Option<Restore>,
        clear: bool,
    ) -> anyhow::Result<(Listing, Option<String>)> {
        let history = &self.shared.store.recovery;
        let list = || {
            history.list().context(
                "Could not read recovery history. Check the data folder or clear the history.",
            )
        };
        let mut note = None;
        if clear {
            history.clear().context(
                "Could not clear recovery history. Check the data folder and try again.",
            )?;
            note = Some("Recovery history cleared.".into());
        }
        if let Some((id, dest)) = restore {
            let list = list()?;
            let version = list
                .versions
                .iter()
                .find(|v| v.id == id)
                .context("This version is no longer available. Refresh the list.")?;
            let mut claim = None;
            let mut restored_project = None;
            if dest.is_none() {
                let p = projects
                    .iter()
                    .find(|p| {
                        p.folders
                            .iter()
                            .any(|f| f.local_path.as_ref() == Some(&version.root))
                    })
                    .context(
                        "The original folder is no longer in a project. Choose Save copy instead.",
                    )?;
                let who = crate::net::Writer {
                    way: crate::net::Way::PulledHere,
                    peer: uuid::Uuid::nil(),
                    computer: "recovery history".into(),
                    project: p.name.clone(),
                };
                let guard = self.shared.writers.claim(p.id, who).map_err(|_| {
                    anyhow::anyhow!("A transfer is writing here. Restore again once it finishes.")
                })?;
                guard.reserve(&version.root)?;
                claim = Some(guard);
                restored_project = Some(p.id);
            }
            let result = history
                .restore(version, dest.as_deref())
                .context("Could not restore this file. Try Save copy in another folder.")?;
            drop(claim);
            if let Some(id) = restored_project {
                self.check_soon(id);
            }
            note = Some(format!("Saved {}.", result.display()));
            return Ok((list, note));
        }
        Ok((list()?, note))
    }
}
