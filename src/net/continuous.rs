//! The continuous pushes and pulls that paired computers have on with this
//! one; `core::continuous` has those that were started here. Each holds a
//! request open here (`Request::Continuous`, `handlers::continuous`), which
//! says that it is still on, and by which it hears that its user here wants
//! it to end. They are in memory alone.

use super::NetEvent;
use super::handlers::GrantUse;
use crate::model::{Direction, InstanceId, ProjectId};
use crate::protocol::Request;
use crate::recovery::Spare;
use at_work::AtWork;
use begins::Begun;
use holding::Watched;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;
use tokio::sync::{Notify, mpsc::UnboundedSender};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

mod at_work;
mod begins;
mod holding;
mod what;
pub(super) use at_work::Steps;
pub(super) use holding::{Holding, Seen};
pub use what::{Brought, OnHere, Over, PassHere, Paths, Timing};
pub(super) use what::{Came, Not, OfPass};

/// How many are remembered of those that this computer's user stopped, for
/// one that wasn't there to hear it, and as many of those that the other
/// computers ended.
const REMEMBERED: usize = 64;

const OVER: &str = "This continuous push or pull is over.";

#[derive(Clone, Default)]
pub struct FromOthers(Arc<Inner>);

#[derive(Default)]
struct Inner {
    all: Mutex<All>,
    changed: Notify,
    timing: Timing,
}

#[derive(Default)]
struct All {
    on: Vec<On>,
    /// The newest last.
    stopped: VecDeque<(InstanceId, Uuid)>,
    /// Ended by their own computers. A request of one can still be on its way
    /// then, over another connection, and would begin it again.
    ended: VecDeque<(InstanceId, Uuid)>,
    begun: Begun,
    at_work: AtWork,
    /// The connections that any of them asked over.
    lines: usize,
    /// The app is on its way out.
    closing: bool,
}

struct On {
    what: OnHere,
    /// Files that a push brings, over all of its passes.
    spare: Arc<Spare>,
    /// Since its last pass that came to its end: what a push brought, or
    /// which files a pull asked for.
    came: Arc<Came>,
    /// Told once it is over, so that nothing more is written for it.
    over: CancellationToken,
    /// The requests that are held for it just now.
    held: usize,
    /// Since when none is.
    quiet: Instant,
    /// Something waits to end it where that goes on.
    waits: bool,
    watched: Option<Watched>,
    /// The command that lets the other computer do it, if it needs one.
    used: Option<GrantUse>,
}

/// A connection that one asked over, for as long as it is open.
pub(super) struct Line(FromOthers);

impl Drop for Line {
    fn drop(&mut self) {
        self.0.lock().lines -= 1;
    }
}

impl FromOthers {
    pub fn with(timing: Timing) -> FromOthers {
        FromOthers(Arc::new(Inner {
            timing,
            ..Default::default()
        }))
    }

    fn lock(&self) -> MutexGuard<'_, All> {
        self.0.all.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Its user here wants none of it any more.
    pub fn stop(&self, id: Uuid, events: &UnboundedSender<NetEvent>) {
        self.take(|w| w.id == id, Over::Here, events);
    }

    /// The other computer isn't paired any more.
    pub(crate) fn forget(&self, peer: InstanceId, events: &UnboundedSender<NetEvent>) {
        self.take(|w| w.peer == peer, Over::Refused, events);
    }

    /// What this computer lets others do changed, or its projects did: every
    /// request that is held is looked at again.
    pub(crate) fn look_again(&self) {
        self.0.changed.notify_waiters();
    }

    /// The app is closing. True where another computer has to hear of it. One
    /// that vanished has none on here after a while, although its connection
    /// can stay open for longer.
    pub(crate) fn close(&self) -> bool {
        let mut all = self.lock();
        all.closing = true;
        for o in &all.on {
            o.over.cancel();
        }
        let any = !all.on.is_empty();
        drop(all);
        self.look_again();
        any
    }

    pub(super) fn line(&self) -> Line {
        self.lock().lines += 1;
        Line(self.clone())
    }

    /// Whether every computer that asked hung up, as each does once it heard
    /// that one is over.
    pub(crate) fn quiet(&self) -> bool {
        self.lock().lines == 0
    }

    /// Whether `req`, which isn't let through, is of one that is on here.
    /// Its user took back what lets it, and that ends it.
    pub(super) fn turned_away(
        &self,
        peer: InstanceId,
        req: &Request,
        events: &UnboundedSender<NetEvent>,
    ) -> bool {
        let id = match req {
            Request::Continuous { id, .. }
            | Request::Manifest { pass: Some(id), .. }
            | Request::BeginPush { pass: Some(id), .. }
            | Request::EndPull { pass: Some(id), .. } => *id,
            _ => return false,
        };
        let known = self.knows(peer, id);
        if known {
            let its = |w: &OnHere| (w.peer, w.id) == (peer, id);
            self.take(its, Over::Refused, events);
        }
        known
    }

    /// The computer that started it says that it is over.
    pub(super) fn over(&self, peer: InstanceId, id: Uuid, events: &UnboundedSender<NetEvent>) {
        remember(&mut self.lock().ended, (peer, id));
        self.take(|w| (w.peer, w.id) == (peer, id), Over::There, events);
    }

    pub(super) fn end(&self, what: &OnHere, how: Over, events: &UnboundedSender<NetEvent>) {
        self.take(|w| (w.peer, w.id) == (what.peer, what.id), how, events);
    }

    fn take(&self, which: impl Fn(&OnHere) -> bool, how: Over, events: &UnboundedSender<NetEvent>) {
        let mut all = self.lock();
        let (over, on) = std::mem::take(&mut all.on)
            .into_iter()
            .partition(|o| which(&o.what));
        all.on = on;
        let over: Vec<On> = over;
        for o in &over {
            o.over.cancel();
            if how == Over::Here {
                remember(&mut all.stopped, (o.what.peer, o.what.id));
            }
        }
        drop(all);
        for o in over {
            // Which files of a pull arrived that it never told of, nobody
            // knows here.
            let rest = match o.what.direction {
                Direction::Push => o.came.take(),
                Direction::Pull => Brought::default(),
            };
            let _ = events.send(NetEvent::ContinuousEnded(o.what, how, rest));
            if let Some(used) = o.used.filter(|_| how == Over::There) {
                used.end(false);
            }
        }
        self.look_again();
    }

    /// Holds a request for `what`, which begins with its first one.
    pub(super) fn hold(
        &self,
        what: OnHere,
        events: &UnboundedSender<NetEvent>,
    ) -> Result<Holding, Not> {
        let mut all = self.lock();
        self.still(&all, &what)?;
        let first = !all.on.iter().any(|o| o.is(&what));
        match all.on.iter_mut().find(|o| o.is(&what)) {
            Some(o) if o.what != what => {
                return Err(Not::No("That is another continuous push or pull."));
            }
            Some(o) => o.held += 1,
            None => {
                all.begin(what, Instant::now())?;
                let _ = events.send(NetEvent::ContinuousBegan(what));
            }
        }
        Ok(Holding {
            of: self.clone(),
            events: events.clone(),
            what,
            first,
        })
    }

    fn still(&self, all: &All, what: &OnHere) -> Result<(), Not> {
        let one = (what.peer, what.id);
        if all.stopped.contains(&one) {
            return Err(Not::Stopped);
        }
        if all.closing {
            return Err(Not::Closing);
        }
        match all.ended.contains(&one) {
            true => Err(Not::No(OVER)),
            false => Ok(()),
        }
    }

    /// What a pass into `project` goes by. None where `peer` has no such push
    /// on here.
    pub(super) fn pass(&self, peer: InstanceId, id: Uuid, project: ProjectId) -> Option<OfPass> {
        let what = OnHere {
            id,
            peer,
            project,
            direction: Direction::Push,
        };
        let mut all = self.lock();
        self.still(&all, &what).ok()?;
        let all = &mut *all;
        let on = all.on.iter().find(|o| o.what == what)?;
        let over = on.over.child_token();
        Some(OfPass {
            id,
            spare: on.spare.clone(),
            came: on.came.clone(),
            steps: all.at_work.begins((peer, project), over),
        })
    }

    /// The continuous pull of `project` that `peer` has on here, `id` if that
    /// is given: the files it asked for since it last said how many arrived.
    pub(super) fn pull(
        &self,
        peer: InstanceId,
        project: ProjectId,
        id: Option<Uuid>,
    ) -> Option<Arc<Came>> {
        let all = self.lock();
        let on = all.on.iter().find(|o| {
            let (w, pull) = (&o.what, o.what.direction == Direction::Pull);
            pull && (w.peer, w.project) == (peer, project) && id.is_none_or(|id| id == w.id)
        });
        on.map(|o| o.came.clone())
    }

    /// Whether `id` is on here for `peer`, to tell its passes from other
    /// transfers.
    pub(super) fn knows(&self, peer: InstanceId, id: Uuid) -> bool {
        let all = self.lock();
        all.on
            .iter()
            .any(|o| (o.what.peer, o.what.id) == (peer, id))
    }
}

fn remember(all: &mut VecDeque<(InstanceId, Uuid)>, one: (InstanceId, Uuid)) {
    all.push_back(one);
    let extra = all.len().saturating_sub(REMEMBERED);
    all.drain(..extra);
}

impl On {
    fn is(&self, what: &OnHere) -> bool {
        (self.what.peer, self.what.id) == (what.peer, what.id)
    }
}
