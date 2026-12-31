//! What the continuous pushes and pulls of this computer share. Their
//! passes take turns with everything else that runs aside of the window
//! (`core::aside`).

use crate::core::lock;
use crate::model::{Direction, InstanceId, ProjectId};
use crate::transfer::continuous::Kept;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use tokio::sync::watch;

/// One project with one computer.
type Pair = (ProjectId, InstanceId);
/// The passes of a pair in one direction.
type Way = (Pair, Direction);

pub(in crate::core) struct Desk {
    pub(super) pace: super::ContinuousPace,
    /// What passes learned, for as long as the app runs: started again, a
    /// push knows what it knew. Taken out by the pass that has the turn.
    learned: Mutex<HashMap<Way, Kept>>,
    /// Counts the changes of what they go by: projects, computers, settings.
    news: watch::Sender<u64>,
    passes: Mutex<HashMap<Pair, u64>>,
    /// Those of this computer that are on, or still say that they end.
    pub(super) on: AtomicUsize,
    /// The app is on its way out.
    pub(super) closing: AtomicBool,
    pub(super) theirs: Mutex<super::theirs::Others>,
    pub(super) noted: Mutex<Vec<super::noted::Noted>>,
}

impl Desk {
    pub(in crate::core) fn new(pace: super::ContinuousPace) -> Desk {
        Desk {
            pace,
            learned: Default::default(),
            news: watch::channel(0).0,
            passes: Default::default(),
            on: Default::default(),
            closing: Default::default(),
            theirs: Default::default(),
            noted: Default::default(),
        }
    }

    /// Something changed that they may go by: each looks at it again.
    pub(in crate::core) fn look_again(&self) {
        self.news.send_modify(|n| *n += 1);
    }

    pub(super) fn news(&self) -> watch::Receiver<u64> {
        self.news.subscribe()
    }

    /// How many passes `project` had with `peer`, by which a check for
    /// changes knows whether it saw the two as they are now.
    pub(in crate::core) fn passes(&self, project: ProjectId, peer: InstanceId) -> u64 {
        let passes = lock(&self.passes);
        passes.get(&(project, peer)).copied().unwrap_or_default()
    }

    pub(super) fn passed(&self, pair: Pair) {
        *lock(&self.passes).entry(pair).or_default() += 1;
    }

    pub(super) fn take(&self, way: Way) -> Kept {
        lock(&self.learned).remove(&way).unwrap_or_default()
    }

    pub(super) fn keep(&self, way: Way, kept: Kept) {
        lock(&self.learned).insert(way, kept);
    }

    /// The one that went this way is over.
    pub(super) fn over(&self, way: Way) {
        if let Some(kept) = lock(&self.learned).get_mut(&way) {
            kept.over();
        }
    }
}
