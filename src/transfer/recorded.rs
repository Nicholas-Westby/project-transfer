//! What a transfer leaves on record: when it was and with whom, on the
//! project, and what both computers hold afterwards.

use super::projects::{now_ms, update_projects};
use crate::model::{Baselines, Direction, FolderId, InstanceId, ProjectId, TransferRecord};
use crate::net::Shared;
use std::collections::HashMap;
use tracing::warn;

/// Which computer started a transfer, so each side describes it from where
/// it sits.
pub enum StartedBy {
    /// This computer, which keeps what both computers hold now: each
    /// folder's baseline, for the next sync between them.
    Here(HashMap<FolderId, Vec<u64>>),
    Peer,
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
    update_projects(shared, |all| {
        let p = all
            .iter_mut()
            .find(|p| p.id == project)
            .ok_or("The project is no longer on this computer.")?;
        p.last_transfer = Some(TransferRecord {
            at_ms,
            peer,
            direction,
            files,
            by_peer: matches!(started, StartedBy::Peer),
        });
        Ok(())
    })
    .await?;
    if let StartedBy::Here(folders) = started {
        let kept = Baselines {
            peer,
            at_ms,
            folders,
        };
        // The transfer went through either way; without this, the next
        // sync infers no removals.
        if let Err(e) = shared.store.save_baselines(project, &kept) {
            warn!("could not keep what both computers hold after the transfer: {e:#}");
        }
    }
    Ok(())
}
