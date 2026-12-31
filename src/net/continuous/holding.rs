//! A request that another computer holds open here for its continuous push
//! or pull, and the files that are watched for a pull meanwhile.

use super::{All, FromOthers, Not, OVER, On, OnHere, Over};
use crate::file_watch::{FileWatch, State};
use crate::ignore_rules::IgnoreSpec;
use crate::manifest::Reads;
use crate::model::{Direction, FolderId, InstanceId};
use crate::net::NetEvent;
use crate::net::handlers::GrantUse;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::sync::{Notify, mpsc::UnboundedSender, watch};
use uuid::Uuid;

/// One request that is held for a session. The session ends some time after
/// the last one goes.
pub(in crate::net) struct Holding {
    pub(super) of: FromOthers,
    pub(super) events: UnboundedSender<NetEvent>,
    pub(super) what: OnHere,
    /// Whether the session began with this one.
    pub(in crate::net) first: bool,
}

/// The files of a project here that another computer pulls as they change.
pub(super) struct Watched {
    places: Vec<PathBuf>,
    ignore: IgnoreSpec,
    watch: FileWatch,
    since: Instant,
    /// What the count stood at as this watch began.
    base: u64,
    /// `State::behind` as each folder was scanned last.
    scanned: HashMap<FolderId, u64>,
}

impl Watched {
    fn seen(&self) -> u64 {
        self.base + self.watch.state().changes
    }

    fn is(&self, places: &[PathBuf], ignore: &IgnoreSpec) -> bool {
        self.places == places && self.ignore == *ignore
    }

    /// When another one may take its place, which has all of the files read
    /// once more. This one may still be at that.
    fn until(&self, often: Duration) -> Instant {
        match self.watch.state().took {
            Some(took) => self.since + often.max(took * 20),
            None => Instant::now() + often,
        }
    }

    /// What it hears of `places`, for a request that wants them by the rules
    /// in `ignore`.
    fn heard(&self, places: &[PathBuf], ignore: &IgnoreSpec, often: Duration) -> Seen {
        let mut heard = self.watch.heard();
        // What was told so far is in the count. A wait that hears of it
        // once more ends at once, and so does the next one.
        heard.mark_unchanged();
        let other = !self.is(places, ignore);
        Seen {
            base: self.base,
            heard,
            until: other.then(|| self.until(often)),
        }
    }
}

impl FromOthers {
    /// How a pass of `id` scans `folder` here, given that the folders' lists
    /// will do for the other computer.
    pub(in crate::net) fn reads(&self, of: (InstanceId, Uuid), folder: FolderId) -> Reads {
        let mut all = self.lock();
        let on = all.on.iter_mut().find(|o| (o.what.peer, o.what.id) == of);
        match on.map(|o| (o.what.direction, &mut o.watched)) {
            // Whatever a push writes over is looked at once more before.
            Some((Direction::Push, _)) => Reads::Lists,
            // A pull misses what a list doesn't show.
            Some((Direction::Pull, Some(w))) => {
                let now = w.watch.state().behind;
                match w.scanned.insert(folder, now) {
                    Some(before) if before == now => Reads::Lists,
                    _ => Reads::Files,
                }
            }
            _ => Reads::Files,
        }
    }
}

impl Holding {
    /// Notes the command that lets the other computer do it. All of the
    /// session is one use of that.
    pub(in crate::net) fn by(&self, used: Option<GrantUse>) {
        let mut all = self.of.lock();
        if let Some(o) = all.on.iter_mut().find(|o| o.is(&self.what)) {
            o.used = used;
        }
    }

    /// Whether it is still on, so that the request can go on waiting.
    pub(in crate::net) fn still(&self) -> Result<(), Not> {
        self.on(&mut self.of.lock()).map(|_| ())
    }

    /// Its session among `all`, or why it is over.
    fn on<'a>(&self, all: &'a mut All) -> Result<&'a mut On, Not> {
        self.of.still(all, &self.what)?;
        let on = all.on.iter_mut().find(|o| o.is(&self.what));
        on.ok_or(Not::No(OVER))
    }

    pub(in crate::net) fn changed(&self) -> &Notify {
        &self.of.0.changed
    }

    pub(in crate::net) fn timing(&self) -> crate::file_watch::Timing {
        self.of.0.timing.files
    }

    /// What is heard of its files so far, if they are watched. It can be over
    /// since it was `still` on, and then this says how.
    pub(in crate::net) fn watched(
        &self,
        places: &[PathBuf],
        ignore: &IgnoreSpec,
    ) -> Result<Option<Seen>, Not> {
        let mut all = self.of.lock();
        let on = self.on(&mut all)?;
        let often = self.timing().often;
        let watched = on.watched.as_ref();
        Ok(watched.map(|w| w.heard(places, ignore, often)))
    }

    /// Has `watch` watch the files in `places` for it from now on, unless
    /// another of its requests saw to that, or to others, a moment ago.
    pub(in crate::net) fn watch(
        &self,
        places: Vec<PathBuf>,
        ignore: &IgnoreSpec,
        watch: impl FnOnce() -> FileWatch,
    ) -> Result<Seen, Not> {
        let mut all = self.of.lock();
        let on = self.on(&mut all)?;
        let often = self.timing().often;
        let now = on.watched.as_ref();
        let now = now.map(|w| (w.heard(&places, ignore, often), w.seen()));
        if let Some((seen, _)) = now.as_ref().filter(|(seen, _)| !seen.is_due()) {
            return Ok(seen.clone());
        }
        let w = Watched {
            watch: watch(),
            since: Instant::now(),
            // Whatever happened in the folders before is news with it.
            base: now.map_or(0, |(_, count)| count + 1),
            scanned: HashMap::new(),
            places,
            ignore: ignore.clone(),
        };
        let w = on.watched.insert(w);
        Ok(w.heard(&w.places, &w.ignore, often))
    }
}

impl Drop for Holding {
    fn drop(&mut self) {
        {
            let mut all = self.of.lock();
            let Some(o) = all.on.iter_mut().find(|o| o.is(&self.what)) else {
                return;
            };
            o.held -= 1;
            if o.held > 0 {
                return;
            }
            o.quiet = Instant::now();
            if std::mem::replace(&mut o.waits, true) {
                return;
            }
        }
        // None as the app ends.
        if let Ok(tasks) = tokio::runtime::Handle::try_current() {
            let (of, events) = (self.of.clone(), self.events.clone());
            tasks.spawn(lost(of, self.what, events));
        }
    }
}

/// Ends `what` once no request was held for it for too long.
async fn lost(of: FromOthers, what: OnHere, events: UnboundedSender<NetEvent>) {
    loop {
        let at = {
            let mut all = of.lock();
            let Some(o) = all.on.iter_mut().find(|o| o.is(&what)) else {
                return;
            };
            o.waits = o.held == 0;
            if !o.waits {
                return;
            }
            o.quiet + of.0.timing.lost
        };
        if at <= Instant::now() {
            return of.end(&what, Over::Lost, &events);
        }
        tokio::time::sleep_until(at.into()).await;
    }
}

/// How often files changed here.
#[derive(Clone)]
pub(in crate::net) struct Seen {
    base: u64,
    pub(in crate::net) heard: watch::Receiver<State>,
    /// Set where they are watched by other rules than the request's: from
    /// when on it can be by those.
    pub(in crate::net) until: Option<Instant>,
}

impl Seen {
    /// Whether another watch is to take its place now.
    pub(in crate::net) fn is_due(&self) -> bool {
        self.until.is_some_and(|at| at <= Instant::now())
    }

    pub(in crate::net) fn count(&self) -> u64 {
        self.base + self.heard.borrow().changes
    }

    pub(in crate::net) fn slow(&self) -> bool {
        self.heard.borrow().slow.is_some()
    }
}

#[cfg(test)]
#[path = "holding_tests.rs"]
mod tests;
