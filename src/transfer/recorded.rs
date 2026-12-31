//! What a transfer leaves on record: when it was and with whom, on the
//! project, and what both computers hold afterwards.

use super::baseline::Settled;
use super::preview::Preview;
use super::projects::{now_ms, update_projects};
use super::records::stored;
use crate::model::{
    Baselines, Direction, FolderId, InstanceId, Project, ProjectId, TransferRecord,
};
use crate::net::Shared;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use tracing::warn;

/// Which computer started a transfer, so each side describes it from where
/// it sits.
pub enum StartedBy {
    /// This computer, which keeps what both computers hold now, for the
    /// next transfer between them.
    Here(Held),
    Peer,
}

/// What both computers hold of the folders of a transfer: each one's
/// baseline, and where it is on this computer and on the other one.
#[derive(Clone, Default)]
pub struct Held {
    pub(super) folders: HashMap<FolderId, Vec<u64>>,
    pub(super) places: HashMap<FolderId, [String; 2]>,
    /// See `Baselines::underway`.
    pub(super) underway: HashMap<FolderId, [Vec<u64>; 2]>,
}

impl Held {
    pub(super) fn of(p: &Preview, folders: HashMap<FolderId, Settled>) -> Held {
        let push = p.request.direction == Direction::Push;
        let place = |f: &super::FolderPreview| {
            let (from, to) = (f.source_path.clone(), f.dest_path.clone());
            (f.folder, if push { [from, to] } else { [to, from] })
        };
        let mut all = Held {
            places: p.folders.iter().map(place).collect(),
            ..Default::default()
        };
        for (id, Settled { held, underway: to }) in folders {
            all.folders.insert(id, held);
            if !to.is_empty() {
                let none = Vec::new();
                let sides = if push { [none, to] } else { [to, none] };
                all.underway.insert(id, sides);
            }
        }
        all
    }

    /// Takes in each folder of `other` that this has nothing of.
    pub(super) fn fill(&mut self, mut other: Held) {
        for (id, prints) in other.folders {
            if let Entry::Vacant(missing) = self.folders.entry(id) {
                missing.insert(prints);
                self.places.extend(other.places.remove_entry(&id));
                self.underway.extend(other.underway.remove_entry(&id));
            }
        }
    }

    /// Takes in the folder `id` as it stands in `kept`.
    pub(super) fn take(&mut self, id: FolderId, kept: &Baselines) {
        fn one<T: Clone>(all: &HashMap<FolderId, T>, id: FolderId) -> Option<(FolderId, T)> {
            Some((id, all.get(&id)?.clone()))
        }
        self.folders.extend(one(&kept.folders, id));
        self.places.extend(one(&kept.places, id));
        self.underway.extend(one(&kept.underway, id));
    }

    /// Drops each folder that is somewhere else on this computer by now, as
    /// `project` says. What the transfer wrote or read is no copy of it.
    fn still_in(&mut self, project: &Project) {
        let now = |id: &FolderId| {
            let f = project.folders.iter().find(|f| f.id == *id)?;
            Some(f.local_path.as_ref()?.display().to_string())
        };
        self.places
            .retain(|id, [here, _]| now(id).as_ref() == Some(here));
        self.folders.retain(|id, _| self.places.contains_key(id));
        self.underway.retain(|id, _| self.places.contains_key(id));
    }
}

impl From<Baselines> for Held {
    fn from(b: Baselines) -> Held {
        Held {
            folders: b.folders,
            places: b.places,
            underway: b.underway,
        }
    }
}

pub async fn record_transfer(
    shared: &Shared,
    project: ProjectId,
    peer: InstanceId,
    direction: Direction,
    files: u64,
    started: StartedBy,
) -> anyhow::Result<()> {
    let at_ms = now_ms();
    let before = match started {
        StartedBy::Here(_) => stored(shared, project, peer),
        StartedBy::Peer => None,
    };
    let held = update_projects(shared, |all| {
        let p = all
            .iter_mut()
            .find(|p| p.id == project)
            .ok_or("The project is no longer on this computer.")?;
        let (by_peer, held) = match started {
            StartedBy::Here(mut held) => {
                // What it left out, such as a folder whose drive is away, is
                // as the last one left it.
                let last = p.last_transfer.as_ref().map(|t| (t.peer, t.at_ms));
                if let Some(b) = before.filter(|b| last == Some((peer, b.at_ms))) {
                    held.fill(b.into());
                }
                held.still_in(p);
                (false, Some(held))
            }
            StartedBy::Peer => (true, None),
        };
        p.last_transfer = Some(TransferRecord {
            at_ms,
            peer,
            direction,
            files,
            by_peer,
        });
        Ok(held)
    })
    .await?;
    match held {
        Some(now) => {
            let kept = Baselines {
                peer,
                at_ms,
                folders: now.folders,
                places: now.places,
                underway: now.underway,
            };
            keep(shared, project, &kept);
        }
        // That computer has the record now, and this one's is outdated.
        None => forget(shared, project, peer),
    }
    Ok(())
}

/// Notes what both hold by now although no transfer came to its end: what
/// arrived of one that this computer started and that broke off, or the next
/// one would take it for a change of the computer it went to, and what a
/// look for a continuous push or pull found alike. The record stays the one
/// of the last transfer that did.
pub(super) async fn record_held(
    shared: &Shared,
    project: ProjectId,
    peer: InstanceId,
    mut held: Held,
) {
    match shared
        .projects
        .read()
        .await
        .iter()
        .find(|p| p.id == project)
    {
        Some(p) => held.still_in(p),
        None => return,
    }
    let mut kept = stored(shared, project, peer).unwrap_or_else(|| Baselines::none(peer));
    kept.underway.retain(|id, _| !held.folders.contains_key(id));
    kept.underway.extend(held.underway);
    kept.folders.extend(held.folders);
    kept.places.extend(held.places);
    keep(shared, project, &kept);
}

fn keep(shared: &Shared, project: ProjectId, kept: &Baselines) {
    // The transfer went through either way; without this, the next sync
    // infers no removals. The one before would have it infer wrong ones.
    if let Err(e) = shared.store.save_baselines(project, kept) {
        warn!("could not keep what both computers hold after the transfer: {e:#}");
        forget(shared, project, kept.peer);
    }
}

fn forget(shared: &Shared, project: ProjectId, peer: InstanceId) {
    if let Err(e) = shared.store.remove_baselines_with(project, peer) {
        warn!("{e:#}");
    }
}
