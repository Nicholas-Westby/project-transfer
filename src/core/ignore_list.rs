//! The ignore list in this computer's settings: patterns added, turned
//! back on, and the whole list checked before any of it is saved.

use super::Core;
use crate::ignore_rules::{DEFAULT_IGNORES, IgnoreSpec, Matcher, trim};
use anyhow::bail;

impl Core {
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
}
