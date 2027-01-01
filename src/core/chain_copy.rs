//! A push or a pull as a step of a chain (`chain::BuiltIn`). Nobody looks
//! it over, so it copies files alone, between folders that both computers
//! have in place already, and nothing at all where the computer that gets
//! them changed something itself, unless the step says that it goes over
//! that. It has no place in the window and no sheet: once nobody has to
//! approve it any more it takes its turn aside (`aside`), gives way to a
//! transfer in the window and starts over after. What it says of all that is
//! in `said`.

use super::aside::{Behind, Turn};
use super::chain_built_in::{Doing, ForAll, Other, Waits};
use super::chain_steps::{Halt, Steps};
use super::lock;
use super::state::RunStatus;
use crate::model::Direction;
use crate::net::Connection;
use crate::transfer::{self, Cancelled, OnlyHere, Preview, Stage, TransferRequest};
use anyhow::bail;
use said::Whose;
use std::sync::Mutex;
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;

mod said;

/// What a look at both copies came to.
enum Planned {
    /// All there is to copy, and what of it the other side never had.
    Copy(Connection, Box<Preview>, Vec<OnlyHere>),
    /// Nothing is to be done, or can be.
    Over(RunStatus),
}

impl Steps<'_> {
    pub(super) async fn copied(
        &self,
        doing: &Doing<'_>,
        direction: Direction,
    ) -> Result<RunStatus, Halt> {
        let other = match self.other(doing.b).await {
            Ok(other) => other,
            Err(e) => return Ok(self.wrong(doing, &e, false)),
        };
        loop {
            if let Some(status) = self.copied_once(doing, direction, &other).await? {
                return Ok(status);
            }
            let text = format!(
                "Made way for a transfer in the window on {}. Starts over once that has ended.",
                doing.here
            );
            self.say(text, false).await;
        }
    }

    /// None where it made way for a transfer in the window.
    async fn copied_once(
        &self,
        doing: &Doing<'_>,
        direction: Direction,
        other: &Other,
    ) -> Result<Option<RunStatus>, Halt> {
        let (tell, mut at) = unbounded_channel();
        let waits = Waits::new(self, doing, &other.name, &tell);
        let gives_way = CancellationToken::new();
        // Taken once the copies are to be read, and kept to the end.
        let turn: Mutex<Option<Turn<'_>>> = Mutex::new(None);
        let ready = async {
            let behind = |behind| {
                let at = match behind {
                    Behind::Window => "the transfer in the window",
                    Behind::Aside => "another transfer",
                };
                let _ = tell.send(format!("Waiting for {at} on {}", doing.here));
            };
            let mine = self.core.turn_aside(gives_way.clone(), behind).await;
            *lock(&turn) = Some(mine);
            waits.reached(Stage::Cleared);
        };
        let planned = async {
            tokio::select! {
                planned = self.planned(doing, direction, other, &waits, ready) => Some(planned),
                () = gives_way.cancelled() => None,
            }
        };
        let (conn, preview, over) = match self.watched(planned, &mut at).await? {
            None => return Ok(None),
            Some(Err(e)) => return Ok(Some(self.wrong(doing, &e, false))),
            Some(Ok(Planned::Over(status))) => return Ok(Some(status)),
            Some(Ok(Planned::Copy(conn, preview, over))) => (conn, preview, over),
        };
        {
            // Either wait can have been long enough for a change of what was
            // looked over.
            let all = self.core.shared.projects.read().await;
            self.still(&all, doing.turn.step)?;
        }
        self.now(doing.turn.running.clone()).await;
        self.copy(doing, other, (conn, *preview, over), &gives_way)
            .await
    }

    async fn planned(
        &self,
        doing: &Doing<'_>,
        direction: Direction,
        other: &Other,
        waits: &Waits<'_>,
        ready: impl Future<Output = ()>,
    ) -> anyhow::Result<Planned> {
        let (core, name) = (self.core, &other.name);
        let conn = core.connect(other.id).await;
        let mut conn = conn.map_err(|e| self.unreached(e, name))?;
        let req = TransferRequest {
            peer: other.id,
            project: self.run.project.id,
            direction,
            send_everything: false,
            only_chosen: false,
        };
        let told = |stage| match stage {
            Stage::Asked => waits.reached(stage),
            // It has its turn to wait for still.
            Stage::Cleared => {}
        };
        // One that goes over changes made there does so also to the last.
        let (shared, bound) = (&core.shared, !doing.b.over);
        let p = transfer::prepare_unseen(&mut conn, shared, req, bound, told, ready);
        let mut p = p.await?;
        if p.link.is_some() {
            bail!(ForAll(format!(
                "This project and the one on {name} have the same name and were never \
                 transferred. Push or pull it once from its page, then run the chain again."
            )));
        }
        // Newer texts of commands would be other steps than were looked
        // over, and would end the chain. Neither does it change the project
        // itself, on either computer.
        (p.files_only, p.description, p.in_place) = (true, false, true);
        let away = self.left_out(doing, &mut p, other).await;
        if p.folders.is_empty() {
            let why = match away {
                true => {
                    "No folder of this project is there on both computers just now, so nothing \
                     was copied. Connect the drive it is on, or choose where it is now on the \
                     project's page."
                }
                false => {
                    "No folder of this project is set up on both computers, so nothing was \
                     copied. Push or pull it once from its page, then run the chain again."
                }
            };
            bail!(ForAll(why.into()));
        }
        let over = match doing.b.over {
            true => transfer::whole(&mut p),
            false => transfer::whole_but_programs(&mut p),
        };
        let whose = Whose::of(direction, doing, other);
        if let Some(why) = whose.emptied(&p) {
            bail!(ForAll(why));
        }
        if !doing.b.over && self.has_changes(&whose, &p, &over).await {
            let to = whose.to;
            return Ok(Planned::Over(RunStatus::Failed(format!(
                "Nothing was copied, as {to} has changes of its own. Look them over on the \
                 project's page, or have the step replace changes made on {to}."
            ))));
        }
        if !p.does_something() {
            self.nothing_to_copy(&whose, &p).await;
            conn.close().await;
            return Ok(Planned::Over(RunStatus::Exited(Some(0))));
        }
        Ok(Planned::Copy(conn, Box::new(p), over))
    }

    async fn copy(
        &self,
        doing: &Doing<'_>,
        other: &Other,
        (mut conn, preview, over): (Connection, Preview, Vec<OnlyHere>),
        gives_way: &CancellationToken,
    ) -> Result<Option<RunStatus>, Halt> {
        let (core, req) = (self.core, preview.request.clone());
        let total = preview.totals().1;
        let (tx, rx) = unbounded_channel();
        // Stop and giving way both leave what is copied whole, and no file
        // half written.
        let stop = self.stop.child_token();
        let copy = async {
            let work =
                transfer::execute(&mut conn, &core.shared, preview.clone(), tx, stop.clone());
            tokio::pin!(work);
            tokio::select! {
                ran = &mut work => ran,
                () = gives_way.cancelled() => {
                    stop.cancel();
                    work.await
                }
            }
        };
        let (ran, ()) = tokio::join!(copy, self.tell_how_far(doing, rx, total));
        core.after_transfer(req.project, None).await;
        let summary = match ran {
            Ok(summary) => summary,
            Err(e) if e.is::<Cancelled>() => {
                return Ok(match self.stop.is_cancelled() {
                    true => Some(RunStatus::Exited(None)),
                    false => None,
                });
            }
            Err(e) => return Ok(Some(self.wrong(doing, &e, true))),
        };
        let whose = Whose::of(req.direction, doing, other);
        self.tell_of(&whose, &preview, &summary, &over).await;
        if req.direction == Direction::Pull {
            let failed = summary.failures.len() as u64;
            let counts = [summary.files, summary.removed, 0, failed];
            core.arrived(req.project, other.id, counts, true);
        }
        let failed = !summary.failures.is_empty();
        Ok(Some(RunStatus::Exited(Some(i32::from(failed)))))
    }
}
