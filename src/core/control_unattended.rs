//! A pull or push run for a program through the control API, as `Pull
//! files` (`control_pull.rs`) or as a transfer (`control_transfer.rs`).
//! Nobody looks it over, and it is the whole transfer all the same, with
//! every line ticked (`transfer::unattended`). It takes the window's one
//! place for a transfer while it runs: the window shows it, and can
//! cancel it.

use super::control_pull_reply::{Waited, reply};
use super::control_pull_words::{Unapproved, Unsaid, Went, WhyStopped, told};
use super::state::TransferState;
use super::{Core, RunClock, lock, progress};
use crate::control::http::Reply;
use crate::control::job::Job;
use crate::control::pull::{Planned, PullEnd};
use crate::model::Direction;
use crate::net::{Busy, Connection};
use crate::protocol::ProjectSummary;
use crate::transfer::chosen::{self, Paths};
use crate::transfer::{self, Cancelled, FolderPreview, Summary, TransferRequest, whole};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// How long a transfer told to stop gets to say how it ended. It checks
/// between files and inside each, so this is for a connection that
/// stopped carrying anything.
const WIND_DOWN: Duration = Duration::from_secs(10);

/// What the transfer's task tells the request that waits for it.
enum Step {
    /// Comparing is over, and writing begins.
    Writing(Planned),
    Went(Went),
}

/// Stops the transfer when the program stops waiting for it.
struct Waiting {
    stop: CancellationToken,
    why: WhyStopped,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.why.program_left();
        self.stop.cancel();
    }
}

impl Core {
    /// Runs the transfer a program asked for, and answers once it has
    /// ended: takes the window's place for a transfer, compares, and then
    /// does all of it.
    pub(super) async fn for_program(&self, job: Job, conn: Connection, asked: Asked) -> Reply {
        let Asked {
            req,
            theirs,
            timeout,
            by,
            only,
        } = asked;
        let clock = RunClock::default();
        let why = WhyStopped::default();
        let (generation, stop) = match self.claim_transfer(&req, &why) {
            Ok(claimed) => claimed,
            Err(busy) => return Reply::error(409, busy),
        };
        // Read again with the place held: unticking the setting stops a
        // transfer that holds it, so one asked for a moment before never
        // starts.
        if let Some(off) = self.transfers_off().await {
            self.release_transfer(generation);
            return off;
        }
        let (tx, mut rx) = mpsc::unbounded_channel();
        let (core, task) = (
            self.clone(),
            (job.clone(), stop.clone(), why.clone(), clock.clone()),
        );
        tokio::spawn(async move {
            let (job, stop, why, clock) = task;
            // Also when this task ends some other way than by its last
            // line, or the window would show a transfer that never ends,
            // and say nothing of one that may have removed things.
            let _place = Place(core.clone(), generation);
            let unsaid = Unsaid::of(&core.ui, &job);
            let run = Run {
                generation,
                stop: &stop,
                why: &why,
                tell: &tx,
                clock: &clock,
                only,
            };
            let record = super::PastRun::transfer(&job, &core.ui, &clock);
            let went = core.unattended(&job, conn, req, &theirs, run).await;
            clock.end(None);
            let (wrong, text) = told(&job, &went, timeout);
            if let Some(record) = record {
                record.print(wrong, text.as_str());
                record.finish((&went).into());
            }
            // Said here, so it is said when the program has left too.
            match wrong {
                true => core.ui.warn(text),
                false => core.ui.info(text),
            }
            unsaid.said();
            let _ = tx.send(Step::Went(went));
        });
        // Leaving this call stops the transfer, as it stops a command.
        let _waiting = Waiting {
            stop: stop.clone(),
            why: why.clone(),
        };
        let mut plan = None;
        let mut out_of_time = false;
        let went = loop {
            let wind_down = tokio::time::sleep(WIND_DOWN);
            let step = tokio::select! {
                // What the pull said comes first: a word that arrives as a
                // wait ends is heard, and the answer goes by it.
                biased;
                step = rx.recv() => step,
                _ = tokio::time::sleep_until(by), if !out_of_time => {
                    out_of_time = true;
                    why.time_ran_out();
                    stop.cancel();
                    continue;
                }
                _ = wind_down, if out_of_time => None,
            };
            match step {
                Some(Step::Writing(p)) => plan = Some(p),
                Some(Step::Went(went)) => break Some(went),
                None => break None,
            }
        };
        let waited = Waited {
            went,
            plan,
            out_of_time,
        };
        let ran = clock.read().unwrap_or_default();
        let me = self.end_here().await;
        reply(&job, &me, waited, timeout, ran)
    }
}

/// What a transfer for a program goes by: the request, what the other
/// computer said of its projects just before, and the program's time.
pub(super) struct Asked {
    pub(super) req: TransferRequest,
    pub(super) theirs: Vec<ProjectSummary>,
    pub(super) timeout: Duration,
    /// When its time runs out.
    pub(super) by: tokio::time::Instant,
    /// The paths it asks for, where that isn't all of the project.
    pub(super) only: Option<Paths>,
}

/// How the transfer's task reaches the rest: the window's place it holds,
/// what stops it and why, and the request waiting for it.
struct Run<'a> {
    generation: u64,
    stop: &'a CancellationToken,
    why: &'a WhyStopped,
    tell: &'a mpsc::UnboundedSender<Step>,
    /// Counts from when nobody's approval is waited for any more.
    clock: &'a RunClock,
    only: Option<Paths>,
}

/// Gives the window's place for a transfer back when dropped.
struct Place(Core, u64);

impl Drop for Place {
    fn drop(&mut self) {
        self.0.release_transfer(self.1);
    }
}

impl Core {
    /// Compares, then does all of it, with nobody to tick a line. `theirs`
    /// is what the other computer said of its projects before. The request
    /// waiting hears when writing begins: before that, nothing has
    /// changed on either computer.
    async fn unattended(
        &self,
        job: &Job,
        mut conn: Connection,
        req: TransferRequest,
        theirs: &[ProjectSummary],
        run: Run<'_>,
    ) -> Went {
        let Run {
            generation,
            stop,
            why,
            tell,
            clock,
            only,
        } = run;
        self.aside_gone().await;
        let started = Instant::now();
        let (name, direction) = (self.peer_name(req.peer), req.direction);
        let told = |stage| clock.reached(stage);
        let compared = tokio::select! {
            p = transfer::prepare_unseen(&mut conn, &self.shared, req, false, told, async {}) => p,
            _ = stop.cancelled() => Err(match clock.unapproved() {
                true => anyhow::Error::from(Cancelled).context(Unapproved),
                false => Cancelled.into(),
            }),
        };
        let mut preview = match compared {
            Ok(p) => p,
            Err(e) => {
                self.release_transfer(generation);
                return Went::Unstarted(e, why.get());
            }
        };
        let (only_here, idle) = match &only {
            None => (whole(&mut preview), None),
            Some(paths) => match chosen::choose(&mut preview, paths) {
                Ok(idle) => (transfer::only_here(&preview), Some(idle)),
                Err(unfit) => {
                    self.release_transfer(generation);
                    return Went::Unstarted(unfit.into(), why.get());
                }
            },
        };
        let id = preview.request.project;
        let here = {
            let all = self.shared.projects.read().await;
            all.iter().find(|p| p.id == id).cloned()
        };
        // Whether the computer written to had the project before.
        let had = match direction {
            Direction::Pull => here.is_some(),
            Direction::Push => theirs.iter().any(|t| t.id == id),
        };
        let mut plan = Planned::of(&preview, only_here, had);
        // A push carries the project, its description too, with each of
        // its folders, so with none of them here it sends nothing and makes
        // no project there.
        let no_folder = direction == Direction::Push && preview.folders.is_empty();
        plan.new_project &= !no_folder;
        // Neither do paths that bring nothing: they leave all as it was.
        let idle_all = idle.is_some() && !preview.does_something();
        plan.new_project &= !idle_all;
        plan.idle = idle;
        // Running is what makes a folder, and what records one as the
        // project's: the answer names every folder as that.
        let placed = |f: &FolderPreview| {
            let has = |p: &crate::model::Project| {
                let known = p.folders.iter().find(|x| x.id == f.folder);
                known.is_some_and(|x| x.local_path.is_some())
            };
            !f.dest_will_be_created && here.as_ref().is_some_and(has)
        };
        let new_there = match direction {
            Direction::Pull => here.is_none() || !preview.folders.iter().all(placed),
            Direction::Push => {
                let new = |f: &FolderPreview| f.dest_will_be_created || !f.dest_set_up;
                !had || preview.link.is_some() || preview.folders.iter().any(new)
            }
        };
        // Nothing to write, in a project that both computers have with
        // all its folders: each would only note a transfer of no files.
        if no_folder || idle_all || (!preview.does_something() && !new_there) {
            conn.close().await;
            self.release_transfer(generation);
            let none = Summary {
                took_ms: started.elapsed().as_millis() as u64,
                ..Default::default()
            };
            return Went::Ended(plan.into(), PullEnd::Done(none));
        }
        {
            let slot = lock(&self.transfer);
            if !slot.current(generation) {
                return Went::Unstarted(Cancelled.into(), why.get());
            }
            let (files, total) = preview.totals();
            self.ui.update(|s| {
                s.transfer = TransferState::Running {
                    done: 0,
                    total,
                    files,
                    current: String::new(),
                    started,
                    left: None,
                }
            });
        }
        let _ = tell.send(Step::Writing(plan.clone()));
        let (tx, rx) = mpsc::unbounded_channel();
        progress::follow(self.ui.clone(), rx, started);
        let link = preview.link.clone();
        let ran = transfer::execute(&mut conn, &self.shared, preview, tx, stop.clone()).await;
        self.after_transfer(id, link.as_ref()).await;
        self.release_transfer(generation);
        let end = match ran {
            Ok(summary) => PullEnd::Done(summary),
            // Turned away before it wrote anything.
            Err(e) if e.is::<Busy>() => return Went::Unstarted(e, why.get()),
            Err(e) if e.downcast_ref::<Cancelled>().is_some() => why.get().end(job.verb()),
            Err(e) => PullEnd::Stopped(super::Stopped::of(&e, true).said(&name)),
        };
        Went::Ended(plan.into(), end)
    }
}
