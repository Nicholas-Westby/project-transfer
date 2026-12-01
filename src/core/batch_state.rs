//! What the window shows of a batch: several projects with one computer,
//! compared one after another, then run after one confirmation.

use crate::model::{InstanceId, ProjectId, TransferKind};
use crate::transfer::{Preview, Summary};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Batch {
    pub peer: InstanceId,
    /// The button that started it. A sync picks each project's way, which
    /// its preview says.
    pub kind: TransferKind,
    pub items: Vec<BatchItem>,
    pub step: BatchStep,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BatchItem {
    /// As asked: one only on the other computer goes by its id there.
    pub project: ProjectId,
    /// As listed when the batch started, so it keeps its name throughout.
    pub name: String,
    /// The comparison's result, once there is one. Shared, as the window
    /// copies the state every frame and a preview grows with its folders.
    pub preview: Option<Arc<Preview>>,
    pub state: ItemState,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ItemState {
    Waiting,
    Comparing,
    /// Compared, and runs when the batch does unless there is nothing to do.
    Ready,
    /// Not part of the batch: a sentence saying why.
    LeftOut(String),
    Running,
    Done(Summary),
    Failed(String),
    /// The batch stopped before its turn.
    NotStarted,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BatchStep {
    Comparing,
    /// Every project compared; waiting for the user to confirm.
    Ready,
    Running(Underway),
    Finished {
        took: Duration,
    },
}

/// A batch on its way: bytes of every project it runs, as a single
/// transfer counts its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Underway {
    pub done: u64,
    pub total: u64,
    pub files: u64,
    pub current: String,
    pub started: Instant,
    pub left: Option<Duration>,
}

impl Batch {
    /// The items the batch runs once confirmed: compared, with something
    /// to do.
    pub fn to_run(&self) -> impl Iterator<Item = (&BatchItem, &Preview)> {
        self.items.iter().filter_map(|i| {
            let p = i.preview.as_deref()?;
            (i.state != ItemState::Waiting
                && i.state != ItemState::Comparing
                && !matches!(i.state, ItemState::LeftOut(_))
                && !p.is_empty())
            .then_some((i, p))
        })
    }

    /// Comparing or running, when nothing else may start.
    pub fn busy(&self) -> bool {
        matches!(self.step, BatchStep::Comparing | BatchStep::Running(_))
    }

    /// Compared, and nothing to run: the sheet only has results to show.
    pub fn nothing_to_do(&self) -> bool {
        self.step == BatchStep::Ready && self.to_run().next().is_none()
    }

    /// Whether any project stopped part way, cancelled or failed.
    pub fn stopped(&self) -> bool {
        self.items
            .iter()
            .any(|i| matches!(i.state, ItemState::Failed(_) | ItemState::NotStarted))
    }
}
