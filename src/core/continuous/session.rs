//! One continuous push or pull, from its start to its end: it waits for a
//! change, makes a pass and waits again. What it hears meanwhile comes from
//! the files here (`file_watch`), from the other computer (`hold`) and from
//! its user, who may change what it goes by (`facts`).

use super::facts::{Facts, What};
use super::hold::{Heard, Hold};
use super::plan::{Idle, Plan};
use super::report::Report;
use super::words::End;
use crate::core::Core;
use crate::core::run_limits::Moment;
use crate::core::runs::Reservation;
use crate::model::Direction;
use crate::net::Connection;
use crate::protocol::Request;
use crate::transfer::continuous::{Cannot, Order, OverThere};
use files::{Files, files_changed};
use rests::LastLook;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::time::{sleep, sleep_until, timeout};
use tokio_util::sync::CancellationToken;

mod files;
mod goes;
mod pass;
mod rests;
mod turn;

/// The longest it waits without a look at the time of day: the other clock
/// may stand still while the computer sleeps.
const TICK: Duration = Duration::from_secs(60);
/// How long the other computer has to hear that it is over.
const GOODBYE: Duration = Duration::from_secs(5);

pub(super) struct Session {
    core: Core,
    what: What,
    facts: Facts,
    order: Order,
    /// Whether the other computer may know of it, also where it never
    /// answered. By `order.told` it did.
    told: bool,
    report: Report,
    plan: Plan,
    idle: Idle,
    /// Kept from one pass to the next.
    conn: Option<Connection>,
    /// For a push: the files here.
    files: Option<Files>,
    /// None before the other computer knows of it, and for one that has no
    /// such thing.
    hold: Option<Hold>,
    /// Since when the other computer can't be reached, by `hold`.
    lost: Option<Instant>,
    /// Since when a pass waits for its turn.
    queues: Option<Instant>,
    /// For a pull: how often files had changed there as the last pass began,
    /// and as the other computer said last.
    covered: u64,
    said: Option<u64>,
    /// When the last pass began that came to its end. What changes from then
    /// on may have been too late for it.
    looked: Option<Instant>,
    /// The next pass looks at each file itself (`manifest::Reads`): it is
    /// the first one, or something suggests that a folder's list won't do.
    closely: bool,
    last: LastLook,
}

impl Session {
    pub(super) fn new(core: Core, facts: Facts, order: Order, report: Report) -> Session {
        let now = Moment::now();
        let pace = core.continuous.pace;
        Session {
            what: report.what,
            facts,
            order,
            told: false,
            report,
            plan: Plan::new(now.at, pace.again),
            idle: Idle::new(now, None),
            conn: None,
            files: None,
            hold: None,
            lost: None,
            queues: None,
            covered: 0,
            said: None,
            looked: None,
            closely: true,
            last: LastLook::No,
            core,
        }
    }

    /// Goes on until it ends, and says so to its user and to the other
    /// computer. `run` is its place among the runs here, whose Stop ends it.
    pub(super) async fn run(mut self, run: Reservation) {
        let end = match self.go_on(&run.stop).await {
            End::Stopped if self.core.continuous.closing.load(Ordering::Relaxed) => End::Quit,
            end => end,
        };
        if end != End::Quit {
            self.core.forget_noted(self.order.id);
        }
        self.catches_up();
        let waits = self.waits();
        let pull = self.what.direction == Direction::Pull;
        let came = self.report.cut.filter(|_| pull && end != End::Quit);
        let Session {
            core,
            what,
            order,
            report,
            facts,
            conn,
            hold,
            lost,
            told,
            ..
        } = self;
        if let Some(part) = came {
            let counts = [part.files, part.removed, 0, 0];
            core.arrived_by(order.id, what.project, what.peer, counts, true);
            core.check_soon(what.project);
        }
        report.ended(&facts, &end, waits);
        let pair = (what.project, what.peer);
        core.continuous.over((pair, what.direction));
        // It can be run again from here on.
        drop(run);
        drop(hold);
        if told && end.is_news(lost.is_some()) {
            let _ = timeout(GOODBYE, core.goodbye(&order, conn)).await;
        }
        core.continuous.on.fetch_sub(1, Ordering::Relaxed);
    }

    async fn go_on(&mut self, stop: &CancellationToken) -> End {
        let mut news = self.core.continuous.news();
        loop {
            news.borrow_and_update();
            let facts = tokio::select! {
                biased;
                () = stop.cancelled() => return End::Stopped,
                facts = self.core.facts(&self.what) => facts,
            };
            match facts {
                Ok(facts) => {
                    if let Err(why) = self.go_by(facts) {
                        return End::Cannot(why);
                    }
                }
                Err(why) => return End::Changed(why),
            }
            self.catches_up();
            let now = Moment::now();
            let mut left = self.idle.left(now);
            let up = left == Some(Duration::ZERO);
            if !up {
                self.goes_on();
            }
            if self.due().is_some_and(|at| at <= now.at) && !self.looks_in_vain() {
                match self.pass(stop, &mut news).await {
                    Some(end) => return end,
                    None => continue,
                }
            }
            // Only then: a change can wait for its turn for as long as a
            // preview is open.
            if up {
                left = match self.rests(now.at) {
                    Ok(listens) => listens,
                    Err(end) => return end,
                };
            }
            let due = self.due().map(|at| at.saturating_duration_since(now.at));
            let wait = due.into_iter().chain(left).fold(TICK, Duration::min);
            tokio::select! {
                () = stop.cancelled() => return End::Stopped,
                _ = news.changed() => {}
                state = files_changed(&mut self.files) => self.noticed(state),
                heard = heard(&mut self.hold) => {
                    if let Some(end) = self.hear(heard) {
                        return end;
                    }
                }
                () = sleep(wait) => {}
            }
        }
    }

    /// Takes in what it goes by from now on.
    fn go_by(&mut self, facts: Facts) -> Result<(), String> {
        let (places, rules) = (&facts.places, &facts.rules);
        let as_before = match &self.files {
            Some(f) => f.are(places, rules),
            // A pull has none, and its hold sends the rules with each request.
            None => self.what.direction == Direction::Pull && *rules == self.facts.rules,
        };
        if !as_before {
            if self.what.direction == Direction::Push {
                self.files = Some(self.watching(places, rules)?);
            }
            // What goes is something else now.
            self.plan.changed();
            self.closely = true;
        }
        let after = facts.stops.after();
        self.idle
            .set(after.map(|t| self.core.continuous.pace.scaled(t)));
        self.facts = facts;
        Ok(())
    }

    fn hear(&mut self, heard: Heard) -> Option<End> {
        match heard {
            Heard::There(there) => {
                self.said = Some(there.seen);
                self.report.slow(&self.facts, there.slow, false);
            }
            Heard::Lost => {
                self.lost = Some(Instant::now());
                self.report.offline(&self.facts);
            }
            Heard::Back => {
                self.lost = None;
                // Nobody looked at either copy since.
                self.closely = true;
                self.report.back(&self.facts);
                self.plan.at_once(Instant::now());
            }
            Heard::Over(e) => return ends(&e),
        }
        None
    }
}

/// How all of it ends by `e`, if it does.
fn ends(e: &anyhow::Error) -> Option<End> {
    if let Some(Cannot(why)) = e.downcast_ref() {
        return Some(End::Cannot(why.clone()));
    }
    e.downcast_ref::<OverThere>().map(|how| End::There(*how))
}

async fn heard(hold: &mut Option<Hold>) -> Heard {
    if let Some(h) = hold
        && let Some(heard) = h.heard().await
    {
        return heard;
    }
    std::future::pending().await
}

async fn until(at: Option<tokio::time::Instant>) {
    match at {
        Some(at) => sleep_until(at).await,
        None => std::future::pending().await,
    }
}

impl Core {
    /// Tells the other computer that it is over, so that it doesn't wait for
    /// it to be heard of again.
    async fn goodbye(&self, order: &Order, conn: Option<Connection>) -> anyhow::Result<()> {
        let mut conn = match conn {
            Some(conn) => conn,
            None => self.connect(order.peer).await?,
        };
        let bye = Request::EndContinuous { id: order.id };
        conn.request(&bye).await?;
        conn.close().await;
        Ok(())
    }
}
