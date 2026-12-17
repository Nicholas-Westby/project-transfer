//! Validate the complete, effective list before persisting any edit.
//! A preview edit also rebuilds the comparison, including Sync's direction.

use super::{Core, TransferState};
use crate::ignore_rules::{
    Conditional, DEFAULT_IGNORES, IgnoreSpec, Matcher, ProjectIgnores, trim,
};
use crate::model::{InstanceSettings, ProjectId};
use anyhow::{bail, ensure};

fn clean(list: Vec<String>) -> Vec<String> {
    list.into_iter()
        .map(|p| trim(&p).to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

fn rules(list: Vec<Conditional>) -> Vec<Conditional> {
    list.into_iter()
        .map(|r| Conditional::new(&r.pattern, &r.alongside))
        .collect()
}

impl Core {
    pub(super) async fn set_ignores(
        &self,
        extra: Vec<String>,
        conditional: Vec<Conditional>,
        always_include: Vec<String>,
        removed_defaults: Vec<String>,
    ) -> anyhow::Result<()> {
        let mut s = self.shared.settings.read().await.clone();
        s.extra_ignores = clean(extra);
        s.conditional_ignores = rules(conditional);
        s.always_include = clean(always_include);
        s.removed_default_ignores = clean(removed_defaults);
        self.save_global(s).await?;
        self.ui.info("Updated the ignore list for all projects.");
        Ok(())
    }

    async fn save_global(&self, s: InstanceSettings) -> anyhow::Result<()> {
        validate(&IgnoreSpec::from_settings(&s))?;
        self.update_settings(|next| {
            next.extra_ignores = s.extra_ignores;
            next.conditional_ignores = s.conditional_ignores;
            next.always_include = s.always_include;
            next.removed_default_ignores = s.removed_default_ignores;
        })
        .await?;
        self.check_all();
        Ok(())
    }

    pub(super) async fn set_project_ignores(
        &self,
        id: ProjectId,
        mut list: ProjectIgnores,
    ) -> anyhow::Result<()> {
        // A first pull can leave files out before the project has a
        // local copy. Save against the same id the pull will adopt.
        let name = {
            let s = self.ui.lock();
            let previewing = match &s.transfer {
                TransferState::Ready(p) => p.local_id() == id,
                TransferState::Batch(b) => b.to_run().any(|(_, p)| p.local_id() == id),
                _ => false,
            };
            let project = s.project(id);
            ensure!(
                previewing || project.is_some() || s.remote_projects.contains_key(&id),
                "That project is no longer on this computer."
            );
            project
                .map(|p| p.name.clone())
                .or_else(|| s.remote_projects.get(&id).map(|p| p.name.clone()))
        };
        list.patterns = clean(list.patterns);
        list.conditional = rules(list.conditional);
        let mut spec = IgnoreSpec::from_settings(&*self.shared.settings.read().await);
        spec.patterns.extend_from_slice(&list.patterns);
        spec.conditional.extend_from_slice(&list.conditional);
        validate(&spec)?;
        self.update_settings(|s| {
            if list.is_empty() {
                s.project_ignores.remove(&id);
            } else {
                s.project_ignores.insert(id, list);
            }
        })
        .await?;
        self.check_soon(id);
        let which = name.map_or("this project".into(), |n| format!("`{n}`"));
        self.ui
            .info(format!("Updated the ignore list for {which}."));
        Ok(())
    }

    pub(super) async fn add_ignore(
        &self,
        project: Option<ProjectId>,
        pattern: String,
        alongside: Option<String>,
    ) -> anyhow::Result<()> {
        let pattern = trim(&pattern).to_string();
        ensure!(!pattern.is_empty(), "Enter a pattern to ignore.");
        let mut s = self.shared.settings.read().await.clone();
        let list = project.map(|id| s.project_ignores.entry(id).or_default());
        let (extra, conditional) = match list {
            Some(list) => (&mut list.patterns, &mut list.conditional),
            None => (&mut s.extra_ignores, &mut s.conditional_ignores),
        };
        let done = if let Some(name) = alongside {
            let rule = Conditional::new(&pattern, &name);
            if conditional.contains(&rule) {
                self.ui.info("That rule is already on the ignore list.");
                return Ok(());
            }
            conditional.push(rule);
            format!("Added {pattern} alongside {name} to the ignore list.")
        } else if project.is_none() && s.removed_default_ignores.contains(&pattern) {
            s.removed_default_ignores.retain(|r| *r != pattern);
            format!("Turned {pattern} back on in the ignore list.")
        } else if extra.contains(&pattern)
            || (project.is_none() && DEFAULT_IGNORES.contains(&pattern.as_str()))
        {
            self.ui
                .info(format!("{pattern} is already on the ignore list."));
            return Ok(());
        } else {
            extra.push(pattern.clone());
            format!("Added {pattern} to the ignore list.")
        };
        if let Some(id) = project {
            self.set_project_ignores(id, s.project_ignores.remove(&id).unwrap_or_default())
                .await?;
        } else {
            self.save_global(s).await?;
            self.ui.info(done);
        }
        self.compare_again()
    }
}

fn validate(spec: &IgnoreSpec) -> anyhow::Result<()> {
    if let Err(e) = Matcher::new(spec) {
        bail!("The ignore list was not changed: {e:#}. Fix the pattern and try again.");
    }
    Ok(())
}
