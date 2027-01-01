//! A compare a program asks for through the control API (`POST
//! /v1/compare`): what differs between this computer's copy of a project
//! and a paired computer's, file by file, read on both and written on
//! neither. It goes wherever a push or a pull of the project could, and
//! "Let programs push and pull projects" turns it off with them.

use super::{Core, RunClock};
use crate::control::compare_body::CompareBody;
use crate::control::compare_pick::pick;
use crate::control::compare_said::{Named, answer};
use crate::control::http::Reply;
use crate::control::projects::Computer;
use crate::control::run::{ONCE_THERE, seconds};
use crate::control::transfer_pick::{computer, gone_to_another};
use crate::transfer::FolderMissing;
use crate::transfer::compare::compare;
use tokio::time::timeout_at;
use tracing::{info, warn};

impl Core {
    pub(super) async fn compare_reply(&self, body: &[u8]) -> Reply {
        if let Some(off) = self.transfers_off().await {
            return off;
        }
        let ask = match CompareBody::read(body) {
            Ok(ask) => ask,
            Err(reply) => return reply,
        };
        let by = tokio::time::Instant::now() + ask.timeout;
        let time = seconds(ask.timeout);
        let peer = {
            let peers = self.shared.peers.read().await;
            match computer(&peers, ask.computer.as_deref()) {
                Ok(peer) => peer.clone(),
                Err(reply) => return reply,
            }
        };
        let name = &peer.name;
        let mut reached = match timeout_at(by, self.reach(&peer)).await {
            Ok(Ok(reached)) => reached,
            Ok(Err(e)) => {
                warn!("a program's compare could not reach {name}: {e:#}");
                return Reply::error(502, format!("{e:#}"));
            }
            Err(_) => {
                return Reply::error(
                    504,
                    format!(
                        "{name} hadn't answered when your {time} ran out, so nothing was \
                         compared. Allow more time with \"timeout_seconds\"."
                    ),
                );
            }
        };
        let here = self.shared.projects.read().await.clone();
        let c = Computer {
            id: peer.id,
            name,
            allows: reached.allows,
            projects: &reached.projects,
            pull_offers: &reached.pull_offers,
            push_offers: &reached.push_offers,
        };
        let picked = match pick(&ask.project, &here, &c) {
            Ok(picked) => picked,
            Err(reply) => return reply,
        };
        let p = &picked.project;
        let made = self.proposals.book.lock().await.made_there(peer.id);
        let another = |mine| gone_to_another(&ask.project, name, &made, mine, "compared");
        if let Some(reply) = p.mine.and_then(another) {
            return reply;
        }
        let named = Named {
            computer: peer.id,
            computer_name: name,
            project: p.id,
            project_name: p.name,
            push: picked.push,
            pull: picked.pull,
        };
        // This computer's id for it, or the other's when it isn't here.
        let id = p.mine.map_or(p.id, |m| m.id);
        let theirs = reached.projects.clone();
        let clock = RunClock::default();
        let told = |stage| clock.reached(stage);
        let looked = compare(&mut reached.conn, &self.shared, id, &theirs, told);
        match timeout_at(by, looked).await {
            Ok(Ok(found)) => {
                let (here, there) = (found.paths.here.count(), found.paths.there.count());
                info!(
                    "a program compared {:?} with {name}: {here} changed here, {there} there",
                    p.name
                );
                let took = clock.read().unwrap_or_default();
                ask.length
                    .of(Reply::json(200, &answer(&named, &found, took)))
            }
            Ok(Err(e)) if e.downcast_ref::<FolderMissing>().is_some() => {
                Reply::error(409, format!("{e:#}"))
            }
            Ok(Err(e)) => {
                warn!(
                    "a program's compare of {:?} with {name} failed: {e:#}",
                    p.name
                );
                // Each computer reads its own copy, and the same words
                // could be of either: say whose it was.
                Reply::error(502, super::Stopped::of(&e, false).said(name))
            }
            Err(_) if clock.unapproved() => Reply::error(
                504,
                format!(
                    "Comparing `{}` with {name} was still waiting for someone there to approve \
                     it when your {time} ran out, so nothing was compared. {ONCE_THERE}",
                    p.name
                ),
            ),
            Err(_) => Reply::error(
                504,
                format!(
                    "Comparing `{}` with {name} took longer than your {time}. Allow more time \
                     with \"timeout_seconds\".",
                    p.name
                ),
            ),
        }
    }
}
