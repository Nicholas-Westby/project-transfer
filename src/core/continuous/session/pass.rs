//! One pass of a continuous push or pull: its connection, its turn, the pass
//! itself while its session goes on listening, and what comes of it.

use super::goes::Goes;
use super::rests::LastLook;
use super::{Session, ends, heard, until};
use crate::core::continuous::hold::Hold;
use crate::core::continuous::words::{self, End};
use crate::core::run_limits::Moment;
use crate::core::{Core, Stopped};
use crate::manifest::Reads;
use crate::model::Direction;
use crate::net::{Busy, Connection, Disconnected, OlderVersion};
use crate::transfer::Cancelled;
use crate::transfer::continuous::{Passed, Reached, pass};
use anyhow::Result;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

/// How long a pass goes on once the other computer isn't heard of.
const LOST: Duration = Duration::from_secs(15);
/// How long a pass has to come to its end once its user chose Stop, which
/// most do by then: nothing is cut short for a moment.
const FINISHES: Duration = Duration::from_millis(300);

impl Session {
    /// Makes a pass, once it is its turn. Gives how all of it ends, where
    /// that is by this one.
    pub(super) async fn pass(
        &mut self,
        stop: &CancellationToken,
        news: &mut watch::Receiver<u64>,
    ) -> Option<End> {
        let core = self.core.clone();
        // Before its turn: a computer that is off keeps nobody else waiting.
        let mut conn = match self.connected(stop).await {
            Ok(conn) => conn,
            Err(end) => return end,
        };
        let gives_way = CancellationToken::new();
        let turn = match self.turn(&core, &gives_way, stop, news).await {
            Ok(turn) => turn,
            Err(end) => {
                self.conn = Some(conn);
                return end;
            }
        };
        self.plan.begins();
        let began = Instant::now();
        self.order.reads = match std::mem::take(&mut self.closely) {
            true => Reads::Files,
            false => Reads::Lists,
        };
        let halt = gives_way.child_token();
        let (done, end) = self.makes(&core, &mut conn, stop, &halt).await;
        self.closely |= done.is_err();
        let gave_way = gives_way.is_cancelled();
        drop(turn);
        match done {
            // Also where the other computer's user chose Stop meanwhile.
            Ok(passed) => {
                self.conn = Some(conn);
                self.looked = Some(began);
                self.passed(passed).await;
                end.or_else(|| stop.is_cancelled().then_some(End::Stopped))
            }
            Err(_) if end.is_some() => end,
            Err(e) if e.is::<Cancelled>() && stop.is_cancelled() => Some(End::Stopped),
            Err(e) if e.is::<Cancelled>() && gave_way => {
                self.plan.gave_way();
                None
            }
            Err(e) => self.broke(&e),
        }
    }

    /// The connection of the pass before, or a new one. Without one, how all
    /// of it ends, if it does.
    async fn connected(&mut self, stop: &CancellationToken) -> Result<Connection, Option<End>> {
        if let Some(conn) = self.conn.take() {
            return Ok(conn);
        }
        let core = self.core.clone();
        tokio::select! {
            conn = core.connect(self.what.peer) => conn.map_err(|e| self.unreached(&e)),
            () = stop.cancelled() => Err(Some(End::Stopped)),
        }
    }

    /// The pass itself, up to its end or until `halt`. Beside what came of
    /// it: how all of it ends, where the other computer said so meanwhile.
    async fn makes(
        &mut self,
        core: &Core,
        conn: &mut Connection,
        stop: &CancellationToken,
        halt: &CancellationToken,
    ) -> (Result<Passed>, Option<End>) {
        let pair = (self.what.project, self.what.peer);
        let way = (pair, self.what.direction);
        let mut kept = core.continuous.take(way);
        let order = self.order.clone();
        let mut end = None;
        let done = {
            let (tell, mut reached) = mpsc::unbounded_channel();
            let told = move |r| {
                let _ = tell.send(r);
            };
            let (progress, mut going) = mpsc::unbounded_channel();
            let passing = pass(conn, &core.shared, &order, &mut kept, told, progress, halt);
            tokio::pin!(passing);
            let mut goes = Goes::default();
            let mut stops = None;
            let done = loop {
                let on = !halt.is_cancelled();
                tokio::select! {
                    done = &mut passing => break done,
                    () = stop.cancelled(), if stops.is_none() => {
                        // An app that closes has less time than that.
                        let closing = core.continuous.closing.load(Ordering::Relaxed);
                        let more = if closing { Duration::ZERO } else { FINISHES };
                        stops = Some(tokio::time::Instant::now() + more);
                    }
                    () = until(stops), if on => halt.cancel(),
                    Some(r) = reached.recv() => {
                        if let Reached::Going(n) = r {
                            goes.begins(n);
                        }
                        self.reached(r);
                    }
                    Some(p) = going.recv() => goes.heard(p),
                    heard = heard(&mut self.hold), if end.is_none() => {
                        end = self.hear(heard);
                        if end.is_some() {
                            halt.cancel();
                        }
                    }
                    () = until(goes.due) => self.report.stands(goes.told()),
                    () = until(self.lost.map(|at| (at + LOST).into())), if on => halt.cancel(),
                }
            };
            // A quick one is through before all of it was heard.
            while let Ok(r) = reached.try_recv() {
                self.reached(r);
            }
            done
        };
        core.continuous.keep(way, kept);
        core.continuous.passed(pair);
        (done, end)
    }

    fn reached(&mut self, r: Reached) {
        match r {
            Reached::Looking => return,
            Reached::Telling => {
                self.told = true;
                return;
            }
            Reached::Known(there) => {
                self.order.told = true;
                self.covered = there.seen;
                if self.hold.is_none() {
                    self.hold = Some(Hold::start(&self.core, &self.order, there));
                }
            }
            Reached::Going(_) => {}
            Reached::Broke(part) => {
                self.report.broke(part);
                // One that never gets to its end doesn't go on for good.
                if self.plan.went_well() {
                    self.idle.tried(Moment::now());
                }
            }
        }
        self.announce();
    }

    /// It is on for good, which Activity says once.
    fn announce(&mut self) {
        if self.report.begins() {
            self.core.ui.info(words::began(&self.what, &self.facts));
            self.core.note_on(&self.order, &self.facts);
        }
    }

    async fn passed(&mut self, p: Passed) {
        self.announce();
        self.order.began = true;
        let now = Moment::now();

        let moved = !p.went.is_empty();
        let stuck = !p.summary.failures.is_empty();
        let stays = stuck || !p.clashes.is_empty();
        self.idle.looked(now, moved, stays);
        let listens = self.core.continuous.pace.known_by();
        self.last = match self.idle.left(now) {
            Some(Duration::ZERO) => self.last.done(now.at + listens),
            _ => LastLook::No,
        };
        self.plan.went(now.at, p.looked, stuck || p.away);
        self.closely |= stuck;
        self.report.passed(&self.facts, &p);
        tracing::debug!(
            "a pass of {} moved {} in {:.2} s",
            self.facts.project,
            p.went.len(),
            p.took.as_secs_f64()
        );
        if moved {
            // Its last transfer shows.
            self.core.sync_projects().await;
        }
        let (project, peer) = (self.what.project, self.what.peer);
        let pulled = moved && self.what.direction == Direction::Pull;
        if pulled {
            let counts = [
                p.summary.files,
                p.summary.removed,
                0,
                p.summary.failures.len() as u64,
            ];
            self.core
                .arrived_by(self.order.id, project, peer, counts, true);
        }
        // A list that was cut says nothing of what comes after its end, and
        // one that isn't of all folders doesn't show.
        let cut = moved && (p.left_more || p.in_part);
        let found = (p.found, p.listing);
        let shown = !p.in_part && self.core.pass_looked(peer, project, found, p.gone);
        if cut || (!shown && pulled) {
            self.core.check_soon(project);
        }
    }

    /// The other computer couldn't be connected to.
    fn unreached(&mut self, e: &anyhow::Error) -> Option<End> {
        // Nothing that waiting helps.
        if e.is::<OlderVersion>() || e.is::<crate::core::pair_again::PairAgain>() {
            return Some(End::Cannot(format!("{e:#}")));
        }
        tracing::debug!("a pass couldn't reach {}: {e:#}", self.facts.peer);
        let tried = self.plan.broke(Instant::now());
        // Often it is back at once, unless it was never there.
        if tried > 1 || !self.report.began {
            self.report.offline(&self.facts);
        }
        None
    }

    fn broke(&mut self, e: &anyhow::Error) -> Option<End> {
        if let Some(end) = ends(e) {
            return Some(end);
        }
        // Stopped because the other computer wasn't heard of.
        if e.is::<Disconnected>() || e.is::<Cancelled>() {
            return self.unreached(e);
        }
        tracing::debug!("a pass of {} failed: {e:#}", self.facts.project);
        let tried = self.plan.broke(Instant::now());
        if e.is::<Busy>() {
            // Another transfer writes here, which takes as long as it takes.
            self.report.queues(tried > 1);
        } else if tried > 1 {
            let why = Stopped::of(e, false).said(&self.facts.peer);
            self.report.trouble(&why);
        }
        None
    }
}
