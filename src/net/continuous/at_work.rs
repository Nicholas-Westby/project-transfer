//! The pushes that write here just now, ordinary ones and the passes of
//! continuous ones. With its connection gone, one still goes on with what it
//! is at, such as a large folder that goes. Nothing tells of that before the
//! same computer looks at the copy here again, for its next transfer, and
//! that look would find it half way.

use super::FromOthers;
use crate::model::{InstanceId, ProjectId};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use tokio_util::sync::CancellationToken;

/// The steps of one push, one at a time: a file gets its name, or something
/// goes.
#[derive(Clone)]
pub(in crate::net) struct Steps {
    one: Arc<Mutex<()>>,
    /// Ends the push.
    pub(in crate::net) over: CancellationToken,
}

impl Steps {
    /// Held for as long as one lasts.
    pub(in crate::net) fn step(&self) -> MutexGuard<'_, ()> {
        self.one.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[derive(Default)]
pub(super) struct AtWork(Vec<Push>);

struct Push {
    /// Whose it is and into which project it writes.
    of: (InstanceId, ProjectId),
    steps: Weak<Mutex<()>>,
    over: CancellationToken,
}

impl AtWork {
    /// One begins with a folder, for as long as anything holds its steps.
    /// `over` ends it.
    pub(super) fn begins(&mut self, of: (InstanceId, ProjectId), over: CancellationToken) -> Steps {
        self.0.retain(|p| p.steps.strong_count() > 0);
        let one = Arc::default();
        self.0.push(Push {
            of,
            steps: Arc::downgrade(&one),
            over: over.clone(),
        });
        Steps { one, over }
    }

    fn end(&self, of: (InstanceId, ProjectId)) -> Vec<Arc<Mutex<()>>> {
        let its = self.0.iter().filter(|p| p.of == of);
        let left = its.filter_map(|p| {
            p.over.cancel();
            p.steps.upgrade()
        });
        left.collect()
    }
}

impl FromOthers {
    /// An ordinary push of `project` from `peer` begins with a folder.
    pub(in crate::net) fn push_begins(&self, peer: InstanceId, project: ProjectId) -> Steps {
        let over = CancellationToken::new();
        self.lock().at_work.begins((peer, project), over)
    }

    /// Ends what is left of the pushes that `peer` had at work in `project`,
    /// once their last step is done.
    pub(in crate::net) async fn settle(&self, peer: InstanceId, project: ProjectId) {
        let left = self.lock().at_work.end((peer, project));
        if left.is_empty() {
            return;
        }
        // One can be a large file whose old version is kept first.
        let wait = move || {
            for one in left {
                drop(one.lock().unwrap_or_else(|e| e.into_inner()));
            }
        };
        let _ = tokio::task::spawn_blocking(wait).await;
    }
}
