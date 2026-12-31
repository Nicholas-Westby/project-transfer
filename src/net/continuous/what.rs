//! What is said of a continuous push or pull that another computer has on
//! here: to this computer's window, to its passes and to the one that asks.

use super::Steps;
use crate::model::{Direction, FolderId, InstanceId, ProjectId};
use crate::recovery::Spare;
use crate::transfer::listed::MOST;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use uuid::Uuid;

/// One of them, as this computer's window shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnHere {
    pub id: Uuid,
    pub peer: InstanceId,
    pub project: ProjectId,
    /// As the other computer has it: a push brings files here.
    pub direction: Direction,
}

/// How one came to its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    /// The computer that started it ended it.
    There,
    /// This computer's user did.
    Here,
    /// Nothing was heard of it for a while.
    Lost,
    /// This computer doesn't let the other one do it any more.
    Refused,
}

#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// How long one stays on that nothing is heard of.
    pub lost: Duration,
    pub files: crate::file_watch::Timing,
}

impl Default for Timing {
    fn default() -> Self {
        Timing {
            lost: Duration::from_secs(30),
            files: Default::default(),
        }
    }
}

/// Files by folder and path, for the list on their project's page: no more
/// than one holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Paths(pub Vec<(FolderId, String)>);

impl Paths {
    pub(in crate::net) fn add(&mut self, folder: FolderId, rel: &str) {
        if self.0.len() < MOST {
            self.0.push((folder, rel.to_owned()));
        }
    }
}

/// A pass of a continuous push or pull that another computer made with this
/// one, and what it moved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassHere {
    /// `OnHere::id`.
    pub id: Uuid,
    pub paths: Paths,
}

/// What a continuous push brought since its last pass that came to its end,
/// or since it began. One that broke off brought what it brought.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Brought {
    pub files: u64,
    pub removed: u64,
    pub paths: Paths,
}

#[derive(Default)]
pub(in crate::net) struct Came {
    all: Mutex<Brought>,
    /// Files that were taken away and aren't in `all` yet. Each counts as it
    /// goes: all of it can be over in the middle of a folder.
    pub(in crate::net) taken: Arc<AtomicU64>,
}

impl Came {
    fn lock(&self) -> MutexGuard<'_, Brought> {
        self.all.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The file `rel` arrived, or was asked for.
    pub(in crate::net) fn came(&self, folder: FolderId, rel: &str) {
        let mut all = self.lock();
        all.files += 1;
        all.paths.add(folder, rel);
    }

    /// `rel` is gone, a folder without any file in it if `empty`: that counts
    /// as one.
    pub(in crate::net) fn went(&self, folder: FolderId, rel: &str, empty: bool) {
        let mut all = self.lock();
        all.removed += u64::from(empty);
        all.paths.add(folder, rel);
    }

    pub(in crate::net) fn take(&self) -> Brought {
        let mut all = std::mem::take(&mut *self.lock());
        all.removed += self.taken.swap(0, Relaxed);
        all
    }
}

/// What a pass of one goes by here.
#[derive(Clone)]
pub(in crate::net) struct OfPass {
    pub(in crate::net) id: Uuid,
    pub(in crate::net) spare: Arc<Spare>,
    pub(in crate::net) came: Arc<Came>,
    /// What ends them ends this pass alone.
    pub(in crate::net) steps: Steps,
}

/// Why one isn't on here, for the computer that asks.
pub(in crate::net) enum Not {
    Stopped,
    Closing,
    /// A sentence for it.
    No(&'static str),
    Because(String),
}
