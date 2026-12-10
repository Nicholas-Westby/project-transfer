//! Pull files run for a program through the control API. Nobody looks
//! this pull over, and it is the whole pull all the same, with every line
//! ticked (`transfer::unattended`). It takes the window's one place for a
//! transfer while it runs: the window shows it, and can cancel it.

use super::control_pull_reply::{Waited, reply};
use super::control_pull_words::{Unsaid, Went, WhyStopped, told};
use super::state::TransferState;
use super::{Core, lock, progress};
use crate::control::commands::{Offered, inputs_for, pick};
use crate::control::http::Reply;
use crate::control::pull::{Planned, PullEnd};
use crate::control::run::{Reached, RunBody, never_started};
use crate::model::Direction;
use crate::net::Connection;
use crate::protocol::{Request, Response};
use crate::remote_commands::PULL_FILES;
use crate::transfer::{self, Cancelled, FolderPreview, Summary, TransferRequest, link, whole};
use anyhow::bail;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// How long a pull told to stop gets to say how it ended. It checks
/// between files and inside each, so this is for a connection that
/// stopped carrying anything.
const WIND_DOWN: Duration = Duration::from_secs(10);

/// What the pull's task tells the request that waits for it.
enum Step {
    /// Comparing is over, and writing begins.
    Writing(Planned),
    Went(Went),
}

/// Stops the pull when the program stops waiting for it.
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
    /// The answer to a program that ran a built-in command: Pull files,
    /// the only one there is.
    pub(super) async fn builtin_reply(
        &self,
        ask: &RunBody,
        mut cmd: Offered,
        started: Instant,
        by: tokio::time::Instant,
    ) -> Reply {
        let (label, name) = (&cmd.command.label, &cmd.computer_name);
        if cmd.command.builtin.as_deref() != Some(PULL_FILES) {
            return Reply::error(
                501,
                format!(
                    "`{label}` on {name} is built in to a newer version of Project Transfer \
                     than this copy, which can't run it. Update Project Transfer on this \
                     computer."
                ),
            );
        }
        if let Err(reply) = inputs_for(&cmd.command, &ask.inputs) {
            return reply;
        }
        let reached = tokio::time::timeout_at(by, self.reach_for_pull(ask, &mut cmd)).await;
        let (conn, req) = match reached {
            Ok(Ok(found)) => found,
            Ok(Err(reply)) => return reply,
            Err(_) => return never_started(&cmd, Reached::Nothing, ask.timeout),
        };
        let (generation, stop) = match self.claim_transfer(&req) {
            Ok(claimed) => claimed,
            Err(why) => return Reply::error(409, why),
        };
        let why = WhyStopped::default();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let (core, task) = (self.clone(), (cmd.clone(), stop.clone(), why.clone()));
        let timeout = ask.timeout;
        tokio::spawn(async move {
            let (cmd, stop, why) = task;
            // Also when this task ends some other way than by its last
            // line, or the window would show a pull that never ends, and
            // say nothing of one that may have removed things.
            let _place = Place(core.clone(), generation);
            let unsaid = Unsaid::of(&core.ui, &cmd);
            let went = core
                .pull_for_program(conn, req, generation, &stop, &why, &tx)
                .await;
            // Said here, so it is said when the program has left too.
            match told(&cmd, &went, timeout) {
                (true, text) => core.ui.warn(text),
                (false, text) => core.ui.info(text),
            }
            unsaid.said();
            let _ = tx.send(Step::Went(went));
        });
        // Leaving this call stops the pull, as it stops a command.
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
        reply(&cmd, waited, timeout, started.elapsed())
    }
}

/// Gives the window's place for a transfer back when dropped.
struct Place(Core, u64);

impl Drop for Place {
    fn drop(&mut self) {
        self.0.release_transfer(self.1);
    }
}

impl Core {
    /// Connects to the computer that keeps `cmd` and hears what it offers
    /// now, as `run_found` does: `cmd` becomes the command as it is then.
    /// With it, the pull to ask for: into the project here that a transfer
    /// matches with that computer's.
    async fn reach_for_pull(
        &self,
        ask: &RunBody,
        cmd: &mut Offered,
    ) -> Result<(Connection, TransferRequest), Reply> {
        let failed = |cmd: &Offered, e: anyhow::Error| {
            let (label, name) = (&cmd.command.label, &cmd.computer_name);
            self.ui.warn(format!(
                "A program on this computer asked {name} for `{label}`: {e:#}"
            ));
            Reply::error(502, format!("{e:#}"))
        };
        let reached = async {
            let mut conn = self.connect(cmd.computer).await?;
            match conn.request(&Request::Status).await? {
                Response::Status {
                    projects,
                    remote_commands,
                    ..
                } => Ok((conn, projects, remote_commands)),
                Response::Refused { reason } => bail!("{reason}"),
                _ => bail!(
                    "{} answered the status request with something else. Update Project \
                     Transfer on both computers.",
                    cmd.computer_name
                ),
            }
        };
        let (conn, theirs, offered) = reached.await.map_err(|e| failed(cmd, e))?;
        self.offers(cmd.computer, offered);
        let now = pick(&self.known_offers(), &ask.want)?.clone();
        if now.computer != cmd.computer || now.command.builtin != cmd.command.builtin {
            return Err(Reply::error(
                503,
                format!(
                    "What `{}` names changed as it was about to run. Ask again.",
                    ask.want.command.trim()
                ),
            ));
        }
        *cmd = now;
        let local = self.shared.projects.read().await;
        let req = TransferRequest {
            peer: cmd.computer,
            project: link::here_for(&local, &theirs, cmd.command.project),
            direction: Direction::Pull,
            send_everything: false,
        };
        Ok((conn, req))
    }

    /// Compares, then pulls all of it, with nobody to tick a line. `tell` hears when
    /// writing begins: before that, nothing here has changed.
    async fn pull_for_program(
        &self,
        mut conn: Connection,
        req: TransferRequest,
        generation: u64,
        stop: &CancellationToken,
        why: &WhyStopped,
        tell: &mpsc::UnboundedSender<Step>,
    ) -> Went {
        let started = Instant::now();
        let name = self.peer_name(req.peer);
        let compared = tokio::select! {
            p = transfer::prepare_unseen(&mut conn, &self.shared, req) => p,
            _ = stop.cancelled() => Err(Cancelled.into()),
        };
        let mut preview = match compared {
            Ok(p) => p,
            Err(e) => {
                self.release_transfer(generation);
                return Went::Unstarted(e, why.get());
            }
        };
        let only_here = whole(&mut preview);
        let id = preview.request.project;
        let here = {
            let all = self.shared.projects.read().await;
            all.iter().find(|p| p.id == id).cloned()
        };
        let plan = Planned::of(&preview, only_here, here.is_some());
        // Running is what makes a folder, and what records one as the
        // project's: the answer names every folder as that.
        let placed = |f: &FolderPreview| {
            let has = |p: &crate::model::Project| {
                let known = p.folders.iter().find(|x| x.id == f.folder);
                known.is_some_and(|x| x.local_path.is_some())
            };
            !f.dest_will_be_created && here.as_ref().is_some_and(has)
        };
        let new_here = here.is_none() || !preview.folders.iter().all(placed);
        // Nothing to write, in a project that is here already with all
        // its folders: each computer would only note a pull of no files.
        if !preview.does_something() && !new_here {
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
            Err(e) if e.downcast_ref::<Cancelled>().is_some() => why.get().end(),
            Err(e) => PullEnd::Stopped(super::Stopped::of(&e, true).said(&name)),
        };
        Went::Ended(plan.into(), end)
    }
}
