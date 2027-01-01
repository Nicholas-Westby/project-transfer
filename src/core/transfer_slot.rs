//! Where a preview waits for its confirmation, with the connection that
//! built it, and where the UI moving on is noticed.

use super::control_pull_words::WhyStopped;
use crate::manifest::Change;
use crate::model::{Direction, FolderId, ProjectId};
use crate::net::Connection;
use crate::transfer::seen::Seen;
use crate::transfer::{BatchRequest, Preview, TransferRequest};
use std::collections::{HashMap, HashSet};
use std::mem::{Discriminant, discriminant};
use tokio_util::sync::CancellationToken;

/// The request behind the open preview as the user made it, for comparing
/// again. A matched project's preview names the other computer's id,
/// which this computer only takes on when the transfer runs.
#[derive(Clone, PartialEq)]
pub(super) enum Asked {
    /// One project, and whether it was a sync.
    One(TransferRequest, bool),
    Batch(BatchRequest),
}

/// The preview and the connection that built it live together, so a
/// confirmed plan can only ever run over its own connection. Generic so the
/// bookkeeping can be tested without a network.
pub(super) struct Slot<C = Connection> {
    /// Bumped whenever the UI moves on, so late results are dropped.
    pub(super) generation: u64,
    /// Told as that happens, so that a look for a preview ends with its
    /// connection. One that went on would leave a request to approve it open
    /// on the other computer, and end this one's next push there as it comes
    /// to read a folder (`FromOthers::settle`).
    look: CancellationToken,
    pub(super) asked: Option<Asked>,
    ready: Option<(C, Preview)>,
    /// A compared batch: the connection that compared it, and each
    /// project's preview in the batch's order, None for one left out.
    batch: Option<(C, Vec<Option<Preview>>)>,
    pub(super) cancel: Option<CancellationToken>,
    /// What stopped a transfer a program asked for, which `cancel` stops.
    pub(super) why: Option<WhyStopped>,
    /// What its user had in front of them as they started it from a list,
    /// which says what is ticked before they choose in the preview.
    pub(super) seen: Option<Seen>,
    /// It does just that, so it runs without one.
    pub(super) at_once: bool,
    /// Lines ticked or unticked in the open preview, oldest first, so that
    /// comparing it again doesn't undo them.
    choices: Vec<(Choice, Option<Was>)>,
}

/// What a line was as it was ticked: which way the preview went, what kind
/// of change it showed there, if the line has one of its own, and whether it
/// replaces something newer.
type Was = (Direction, Option<Discriminant<Change>>, bool);

/// What each line of `p` that `choices` are about is.
fn lines<'p>(p: &'p Preview) -> impl Fn(&Choice) -> Option<Was> + 'p {
    let kinds: HashMap<(FolderId, &str), _> = p
        .folders
        .iter()
        .flat_map(|f| {
            let changes = f.plan.changes.iter();
            let kind = |c: &'p Change| (discriminant(c), f.newer.contains(c.rel()));
            changes.map(move |c| ((f.folder, c.rel()), kind(c)))
        })
        .collect();
    move |c| {
        let known = kinds.get(&(c.folder, c.rel.as_str())).copied();
        let (kind, newer) = known.unzip();
        let was = (p.request.direction, kind, newer.unwrap_or_default());
        (p.request.project == c.project).then_some(was)
    }
}

/// A line of a preview ticked or unticked: its project, folder and path.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Choice {
    pub(super) project: ProjectId,
    pub(super) folder: FolderId,
    pub(super) rel: String,
    pub(super) ticked: bool,
}

/// Makes `choices` in `p`, those it ticks first of all taken off its
/// unticked lines: a line ticked before the folder over it would have the
/// rest of that folder unticked one by one.
pub(super) fn apply_all(choices: &[Choice], p: &mut Preview) {
    let project = p.request.project;
    let ticks = |c: &&Choice| c.ticked && c.project == project;
    for c in choices.iter().filter(ticks) {
        if let Some(f) = p.folders.iter_mut().find(|f| f.folder == c.folder) {
            f.unticked.remove(&c.rel);
        }
    }
    for c in choices {
        c.apply(p);
    }
}

impl Choice {
    fn line(&self) -> (ProjectId, FolderId, &str) {
        (self.project, self.folder, &self.rel)
    }

    /// Makes the choice in `p`, if it is about `p`'s project.
    pub(super) fn apply(&self, p: &mut Preview) {
        if p.request.project != self.project {
            return;
        }
        if let Some(f) = p.folders.iter_mut().find(|f| f.folder == self.folder) {
            match self.ticked {
                true => f.tick(&self.rel),
                false => f.untick(&self.rel),
            }
        }
    }
}

impl<C> Default for Slot<C> {
    fn default() -> Slot<C> {
        Slot {
            generation: 0,
            look: CancellationToken::new(),
            asked: None,
            ready: None,
            batch: None,
            cancel: None,
            why: None,
            seen: None,
            at_once: false,
            choices: Vec::new(),
        }
    }
}

impl<C> Slot<C> {
    /// Forgets any preview, ends the look for one, and returns the
    /// generation a new one must match.
    pub(super) fn reset(&mut self) -> u64 {
        self.generation += 1;
        std::mem::take(&mut self.look).cancel();
        self.ready = None;
        self.batch = None;
        self.at_once = false;
        self.generation
    }

    /// Notes the request behind the next preview. Lines ticked or unticked
    /// stay only while it is the same request, compared again.
    pub(super) fn ask(&mut self, asked: Asked) {
        if self.asked.as_ref() != Some(&asked) {
            self.choices.clear();
            self.seen = None;
        }
        self.asked = Some(asked);
    }

    /// Forgets the request and its choices once the preview is closed.
    pub(super) fn close(&mut self) {
        self.reset();
        self.asked = None;
        self.choices.clear();
        self.seen = None;
    }

    /// Records lines ticked or unticked, and makes the choices in the
    /// preview waiting here.
    pub(super) fn choose(&mut self, choices: Vec<Choice>) {
        let one = self.ready.iter_mut().map(|(_, p)| p);
        let several = self.batch.iter_mut().flat_map(|(_, ps)| ps);
        let mut was = vec![None; choices.len()];
        for p in one.chain(several.flatten()) {
            let line = lines(p);
            for (was, c) in was.iter_mut().zip(&choices) {
                *was = was.or_else(|| line(c));
            }
            drop(line);
            apply_all(&choices, p);
        }
        let new: HashSet<_> = choices.iter().map(Choice::line).collect();
        self.choices.retain(|(o, _)| !new.contains(&o.line()));
        self.choices.extend(choices.into_iter().zip(was));
    }

    /// Makes the choices so far in a new preview of the same request. A line
    /// ticked as one thing isn't ticked as another: a file that was to be
    /// sent could by now be one to remove, as the sync turned around, or one
    /// that the other computer changed.
    pub(super) fn apply_choices(&self, p: &mut Preview) {
        if let Some(seen) = &self.seen {
            seen.tick(p);
        }
        let holds: Vec<bool> = {
            let line = lines(p);
            let same =
                |(c, was): &(Choice, Option<Was>)| !c.ticked || was.is_none() || *was == line(c);
            self.choices.iter().map(same).collect()
        };
        for ((c, _), _) in self.choices.iter().zip(holds).filter(|(_, holds)| *holds) {
            c.apply(p);
        }
    }

    /// Whether nothing moved on since `generation` started.
    pub(super) fn current(&self, generation: u64) -> bool {
        self.generation == generation
    }

    pub(super) fn generation(&self) -> u64 {
        self.generation
    }

    /// Cancelled once nothing waits any more for a look that starts now.
    pub(super) fn look(&self) -> CancellationToken {
        self.look.clone()
    }

    /// Keeps a compared batch only if nothing moved on since it started.
    pub(super) fn offer_batch(
        &mut self,
        generation: u64,
        conn: C,
        previews: Vec<Option<Preview>>,
    ) -> bool {
        if generation != self.generation {
            return false;
        }
        self.batch = Some((conn, previews));
        true
    }

    /// The confirmed batch, to run; its choices are made.
    pub(super) fn take_batch(&mut self) -> Option<(C, Vec<Option<Preview>>)> {
        self.choices.clear();
        self.batch.take()
    }

    pub(super) fn has_batch(&self) -> bool {
        self.batch.is_some()
    }

    /// Keeps a finished preview only if nothing moved on since it started.
    pub(super) fn offer(&mut self, generation: u64, conn: C, preview: Preview) -> bool {
        if generation != self.generation {
            return false;
        }
        self.ready = Some((conn, preview));
        true
    }

    /// The confirmed preview, to run; its choices are made.
    pub(super) fn take_ready(&mut self) -> Option<(C, Preview)> {
        self.choices.clear();
        self.ready.take()
    }
}
