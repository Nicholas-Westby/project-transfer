//! What a transfer writes down of the project it is of: that a pull brings
//! it here, and what both computers hold once it broke off.

use super::Run;
use super::window::{Awaiting, unless};
use crate::manifest::Change;
use crate::model::{Folder, Project};
use crate::net::Shared;
use crate::protocol::{Request, Response};
use crate::transfer::baseline::{self, Settled};
use crate::transfer::home::resolve;
use crate::transfer::prepare::{local_project, unexpected};
use crate::transfer::preview::{FolderPreview, Preview};
use crate::transfer::projects::{adopt, update_projects};
use crate::transfer::recorded::{Held, record_held};
use anyhow::Context;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

impl Run<'_> {
    /// Records the pulled project here before writing, keeping existing paths
    /// and giving new folders the paths the preview showed.
    pub(super) async fn take_in_project(
        &mut self,
        shared: &Shared,
        preview: &Preview,
    ) -> anyhow::Result<Project> {
        let id = preview.request.project;
        let ask = Request::ProjectInfo { project: id };
        let info = match unless(self.cancel, self.conn.request(&ask)).await? {
            Response::ProjectInfo(Some(i)) => i,
            other => return Err(unexpected(self.conn, "the project request", other)),
        };
        let hints: HashMap<_, _> = info
            .folders
            .iter()
            .filter_map(|f| {
                Some((
                    f.id,
                    resolve(shared.home.as_deref(), f.home_hint.as_deref()?)?,
                ))
            })
            .collect();
        let incoming = Project {
            id,
            name: info.name,
            folders: info
                .folders
                .into_iter()
                .map(|f| Folder {
                    id: f.id,
                    name: f.name,
                    local_path: None,
                })
                .collect(),
            primary: info.primary,
            commands: Vec::new(),
            last_transfer: None,
            description: match preview.request.only_chosen && !preview.description {
                true => Default::default(),
                false => info.description,
            },
        };
        let goes = |f: &&FolderPreview| !preview.request.only_chosen || f.chosen().next().is_some();
        let chosen: HashMap<_, _> = preview
            .folders
            .iter()
            .filter(goes)
            .map(|f| (f.folder, PathBuf::from(&f.dest_path)))
            .collect();
        let pf = shared.settings.read().await.projects_folder.clone();
        // Where the other computer keeps a folder places none here unseen,
        // nor one that nothing was ticked in.
        let place = !preview.unseen && !preview.request.only_chosen;
        let hints = place.then_some(&hints);
        update_projects(shared, |all| adopt(all, &incoming, &pf, &chosen, hints)).await?;
        local_project(shared, id)
            .await
            .context("The project could not be recorded.")
    }

    /// Keeps for the record what a transfer that broke off brought over.
    pub(super) async fn keep_part(&mut self, shared: &Shared, preview: &Preview) {
        let mut both = std::mem::take(&mut self.both);
        let mut any = !both.is_empty() || !self.went.is_empty();
        for fp in &preview.folders {
            let went = |c: &&Change| self.at == Some(fp.folder) && self.went.contains(c.rel());
            let left = || fp.chosen().filter(|c| !went(c)).map(Change::rel).collect();
            let now = both.entry(fp.folder);
            let now = now.or_insert_with(|| self.settled(fp, &left()));
            any |= !now.underway.is_empty();
        }
        if any {
            let (req, held) = (&preview.request, Held::of(preview, both));
            let held = self.with_left_out(held);
            record_held(shared, req.project, req.peer, held).await;
        }
    }

    /// What both computers hold of `fp` once it went, but for what is in
    /// `failed`.
    pub(super) fn settled(&self, fp: &FolderPreview, failed: &HashSet<&str>) -> Settled {
        let mut held = baseline::settled(fp, failed);
        if self.at != Some(fp.folder) {
            return Settled {
                held,
                ..Default::default()
            };
        }
        baseline::as_sent(&mut held, fp, failed, &self.sent);
        baseline::by_own_time(&mut held, fp, failed, &self.own_times);
        let unsure = self.in_flight.iter().filter_map(|a| match a {
            Awaiting::Answer { rel, .. } => Some(rel.as_str()),
            Awaiting::File { .. } => None,
        });
        let failures = self.summary.failures.iter();
        let in_part = failures.filter(|f| f.part_gone && f.folder == fp.name);
        let unsure = unsure.chain(in_part.map(|f| f.rel.as_str())).collect();
        let underway = baseline::underway(&mut held, fp, &unsure, &self.sent);
        Settled { held, underway }
    }
}
