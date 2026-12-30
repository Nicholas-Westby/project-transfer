//! Saving and deleting shared secrets, and which commands get them.

use super::{Core, lock};
use crate::model::{Command, CommandId, ProjectId};
use crate::secrets::{self, Secret, SecretId};
use crate::transfer::commands::update_commands;
use crate::transfer::projects::now_ms;
use anyhow::{Context, bail};

/// "1 command gets it", or how many do.
fn gets(n: usize) -> String {
    match n {
        0 => "No command gets it yet.".into(),
        1 => "1 command gets it.".into(),
        n => format!("{n} commands get it."),
    }
}

impl Core {
    pub(super) async fn save_secret(
        &self,
        mut secret: Secret,
        to: Option<Vec<(ProjectId, CommandId)>>,
    ) -> anyhow::Result<()> {
        secret.name = secret.name.trim().to_owned();
        let (id, name) = (secret.id, secret.name.clone());
        {
            let mut all = lock(&self.shared.secrets);
            if let Some(why) = secret.problem(&all) {
                bail!("The secret was not saved. {why}");
            }
            let mut next = all.clone();
            match next.iter_mut().find(|s| s.id == id) {
                Some(old) => *old = secret,
                None => next.push(secret),
            }
            next.sort_by_cached_key(|s| s.name.to_ascii_lowercase());
            self.shared.store.save_secrets(&next)?;
            *all = next;
        }
        self.sync_secrets();
        if let Some(to) = to {
            update_commands(&self.shared, |all, _| {
                Ok(secrets::give(all, id, &to, now_ms()))
            })
            .await?;
            self.sync_projects().await;
        }
        let used = secrets::users(&self.shared.projects.read().await, id).len();
        self.ui
            .info(format!("Saved the shared secret {name}. {}", gets(used)));
        Ok(())
    }

    /// Off its commands first: should the rest fail, it is one that no
    /// command gets, and not commands that name one that is gone.
    pub(super) async fn delete_secret(&self, id: SecretId) -> anyhow::Result<()> {
        let taken = update_commands(&self.shared, |all, _| {
            Ok(secrets::give(all, id, &[], now_ms()))
        })
        .await?;
        self.sync_projects().await;
        let gone = {
            let mut all = lock(&self.shared.secrets);
            let at = all.iter().position(|s| s.id == id);
            let at = at.context("That secret was deleted already.")?;
            let mut next = all.clone();
            let gone = next.remove(at);
            self.shared.store.save_secrets(&next)?;
            *all = next;
            gone
        };
        self.sync_secrets();
        let from = match taken {
            0 => String::new(),
            1 => " 1 command no longer gets it.".into(),
            n => format!(" {n} commands no longer get it."),
        };
        self.ui
            .info(format!("Deleted the shared secret {}.{from}", gone.name));
        Ok(())
    }

    fn sync_secrets(&self) {
        let all = lock(&self.shared.secrets).clone();
        self.ui.update(|s| s.secrets = all);
    }

    /// What a run of `c` finds in its environment, given `inputs`.
    pub(super) fn environment(
        &self,
        c: &Command,
        inputs: Vec<(String, String)>,
    ) -> Vec<(String, String)> {
        c.environment(inputs, &lock(&self.shared.secrets))
    }
}
