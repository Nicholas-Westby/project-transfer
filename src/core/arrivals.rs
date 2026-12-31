//! Transfers that brought files to this computer since the app started, for
//! the inbox: one its user pulled, and one another computer pushed. How many
//! files came and from where, never which: that is in the log.

use super::Core;
use crate::model::{InstanceId, ProjectId};
use crate::transfer::projects::now_ms;
use uuid::Uuid;

/// How many are kept.
const MOST: usize = 50;

#[derive(Clone, Debug, PartialEq)]
pub struct Arrival {
    pub id: Uuid,
    pub at_ms: i64,
    pub project: ProjectId,
    pub project_name: String,
    pub from: String,
    pub files: u64,
    /// Files and folders that were removed here, a folder as one.
    pub removed: u64,
    /// Files it replaced or removed that can be restored.
    pub kept: u64,
    /// Files that could not be written here.
    pub failed: u64,
    /// This computer's user asked for it, so it is no news to them.
    pub asked: bool,
}

impl Core {
    pub(super) fn arrived(
        &self,
        project: ProjectId,
        peer: InstanceId,
        counts: [u64; 4],
        asked: bool,
    ) {
        let [files, removed, _, failed] = counts;
        if files + removed + failed > 0 {
            self.arrived_as(Uuid::new_v4(), project, peer, counts, asked);
        }
    }

    pub(super) fn arrived_as(
        &self,
        id: Uuid,
        project: ProjectId,
        peer: InstanceId,
        [files, removed, kept, failed]: [u64; 4],
        asked: bool,
    ) {
        let from = self.peer_name(peer);
        self.ui.update(|s| {
            let name = s.project(project).map(|p| p.name.clone());
            let new = Arrival {
                id,
                at_ms: now_ms(),
                project,
                project_name: name.unwrap_or_else(|| "a project".into()),
                from,
                files,
                removed,
                kept,
                failed,
                asked,
            };
            s.arrivals.insert(0, new);
            s.arrivals.truncate(MOST);
        });
    }
}
