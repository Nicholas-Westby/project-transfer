//! One pass of a continuous push or pull (`core::continuous`): both copies
//! are looked at, and what the sending computer alone changed since they were
//! alike goes. It is a transfer of chosen files with those ticked
//! (`Seen::tick`), which nobody looks over, so whatever the receiving
//! computer changed, or both did, stays as it is on both. No command and no
//! description goes along, and no folder gets a place by it.

use super::changed::Edit;
use super::check::{Found, counted};
use super::execute::execute_pass;
use super::listed::{Listed, Listing};
use super::recorded::Held;
use super::{AsScanned, Cancelled, LeftOut, Preview, Progress, Summary};
use crate::ignore_rules::IgnoreSpec;
use crate::manifest::Reads;
use crate::model::{Direction, FolderId, InstanceId, ProjectId};
use crate::net::{Connection, Shared};
use crate::protocol::Request;
use crate::recovery::Spare;
use looks::looks;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

mod broke;
mod gone;
mod kept;
mod looks;
mod may;
mod went;

pub(super) use broke::Asked;
pub use kept::Kept;
pub(super) use kept::{Copies, OfPass, Record};
pub use may::{Cannot, OverThere, read};
pub use went::{Unheld, Went};

/// What a continuous push or pull keeps going, as each of its passes needs
/// it.
#[derive(Clone)]
pub struct Order {
    /// By which both computers know it.
    pub id: Uuid,
    pub peer: InstanceId,
    pub project: ProjectId,
    pub direction: Direction,
    /// For a pull, whose files arrive here.
    pub(crate) spare: Arc<Spare>,
    /// Whether the other computer was told of it already.
    pub told: bool,
    /// Whether a pass came to its end already. From then on a folder that
    /// nothing tells of is left out until something does, as one that its
    /// user moved, and before it all of this can't start.
    pub began: bool,
    /// Where the next pass may have sizes and times from.
    pub(crate) reads: Reads,
}

/// How far a pass came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reached {
    /// The other computer lets this one do it, and the two copies are
    /// compared.
    Looking,
    /// The other computer is told that it is on, and may know it from here on
    /// although its answer never comes.
    Telling,
    /// The other computer knows that it is on.
    Known(There),
    /// This many files go now.
    Going(u64),
    /// Not all of them went: the pass is cut short, after this.
    Broke(Part),
}

/// What a pass moved by the time it broke off, as far as this computer knows:
/// one it pushes to can be in the middle of a folder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Part {
    pub files: u64,
    /// Files taken away here.
    pub removed: u64,
}

/// What a pass did and found.
#[derive(Debug)]
pub struct Passed {
    pub went: Vec<Went>,
    /// What moved, and what failed.
    pub summary: Summary,
    /// What still differs in the folders it covers and stays so, as another
    /// computer than the sending one had a hand in it.
    pub left: Vec<Listed>,
    /// Those among them that the sending computer changed too: what its user
    /// did to them doesn't go.
    pub clashes: Vec<Listed>,
    /// More was left than the list has room for.
    pub left_more: bool,
    /// Names that stay where they are, as one of the two disks can't hold
    /// them. They are in neither list.
    pub unheld: Vec<Unheld>,
    /// The names of the folders that it brings in line.
    pub covers: Vec<String>,
    /// Folders it leaves out, with the reasons.
    pub left_out: Vec<LeftOut>,
    /// One of those can be back any moment, which nothing may tell of.
    pub away: bool,
    /// As a check for changes finds the project now.
    pub found: Found,
    pub listing: Listing,
    /// These two don't tell of all of it: a folder isn't where this computer
    /// has it.
    pub in_part: bool,
    /// Files that went, as the list for the project's page has them.
    pub gone: Vec<Listed>,
    /// None for an older version there, which doesn't know of it.
    pub there: Option<There>,
    /// How long the look at both copies took, and all of it.
    pub looked: Duration,
    pub took: Duration,
}

impl Passed {
    /// Whether it did nothing that is told of.
    pub fn quiet(&self) -> bool {
        self.went.is_empty() && self.summary.failures.is_empty() && self.left_out.is_empty()
    }
}

/// What the other computer says of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct There {
    /// For a pull: how often files had changed there before the look.
    pub seen: u64,
    /// Its system doesn't tell it of changes.
    pub slow: bool,
}

/// What `execute` does otherwise for a pass, and what it tells of it.
#[derive(Default)]
pub(super) struct Pass {
    pub(super) id: Option<Uuid>,
    pub(super) spare: Arc<Spare>,
    /// For a pull: the folders here as its own look found them.
    pub(super) scanned: HashMap<FolderId, Arc<AsScanned>>,
    pub(super) asked: HashMap<FolderId, Asked>,
    /// What both held by its look, which stays so of the folders it leaves
    /// out.
    pub(super) held: Held,
    /// Files that arrived by the ones before it, of which the other computer
    /// hasn't heard yet.
    pub(super) late: u64,
    /// For a pull: files taken away here, each as it goes.
    pub(super) taken: Arc<AtomicU64>,
    /// Files that arrived before it broke off.
    pub(super) files: u64,
}

/// Looks at both copies and brings over what goes. After an error the
/// connection is out of step. `told` hears how far it is.
pub async fn pass(
    conn: &mut Connection,
    shared: &Shared,
    order: &Order,
    kept: &mut Kept,
    told: impl Fn(Reached),
    progress: UnboundedSender<Progress>,
    cancel: &CancellationToken,
) -> anyhow::Result<Passed> {
    let started = Instant::now();
    // Dropped half-way, it leaves the connection out of step, as an error
    // does.
    let looks = tokio::select! {
        done = looks(conn, shared, order, kept, &told) => done?,
        () = cancel.cancelled() => return Err(Cancelled.into()),
    };
    let looked = started.elapsed();
    let (found, listing) = counted(looks.looked);
    let mut passed = Passed {
        went: Vec::new(),
        summary: Summary::default(),
        left: Vec::new(),
        clashes: Vec::new(),
        left_more: listing.cut_here || listing.cut_there,
        unheld: Vec::new(),
        covers: looks.covered.names,
        left_out: looks.covered.left_out,
        away: looks.covered.away,
        found,
        listing,
        in_part: looks.covered.in_part,
        gone: Vec::new(),
        there: looks.there,
        looked,
        took: Duration::ZERO,
    };
    let names = looks.preview.as_ref();
    let names = names.map(|p| went::Names::of(&p.folders, &passed.listing));
    if let Some(preview) = looks.preview.filter(Preview::does_something) {
        let going = preview.counts();
        told(Reached::Going(
            going.added + going.changed + going.removed_files,
        ));
        let lines = went::Lines::of(&preview, &passed.listing);
        let mut pass = Pass {
            id: looks.there.map(|_| order.id),
            spare: order.spare.clone(),
            scanned: looks.scanned,
            held: looks.held,
            late: kept.came_late(),
            ..Default::default()
        };
        let cancel = cancel.clone();
        match execute_pass(conn, shared, preview, progress, cancel, &mut pass).await {
            Ok(summary) => {
                passed.went = lines.went(&summary.failures);
                passed.gone = lines.gone(&passed.listing, &summary.failures);
                passed.summary = summary;
            }
            Err(e) => {
                kept.broke_off(pass.asked);
                told(Reached::Broke(Part {
                    files: pass.files,
                    removed: pass.taken.load(Relaxed),
                }));
                return Err(e);
            }
        }
    }
    broke::told(&mut passed, kept.late());
    let names = names.unwrap_or_default();
    went::left(&mut passed, order.direction, &looks.covered.folders, names);
    passed.took = started.elapsed();
    Ok(passed)
}

/// The request by which the other computer knows that `order` is on
/// (`net::continuous`), held there for up to `wait` seconds once `seen` is
/// what this computer knows of.
pub async fn on(shared: &Shared, order: &Order, seen: u64, wait: u32) -> Request {
    let ignore = match order.direction {
        Direction::Push => None,
        Direction::Pull => {
            let settings = shared.settings.read().await;
            Some(IgnoreSpec::for_project(&settings, order.project).spelled_out())
        }
    };
    Request::Continuous {
        id: order.id,
        project: order.project,
        direction: order.direction,
        seen,
        ignore,
        wait,
    }
}

#[cfg(test)]
#[path = "continuous/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "continuous/rounded_tests.rs"]
mod rounded_tests;
