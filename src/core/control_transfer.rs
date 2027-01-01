//! A pull or push a program asks for as a transfer through the control
//! API (`POST /v1/transfer`), and the list of what it can ask for (`GET
//! /v1/projects`). Both, and both built-ins, are refused while this
//! computer's user has turned such transfers off.

use super::Core;
use super::control_unattended::Asked;
use super::remote_offers::Asking;
use crate::control::http::Reply;
use crate::control::job::{Job, asked, done};
use crate::control::projects::listed;
use crate::control::run::seconds;
use crate::control::transfer_body::TransferBody;
use crate::control::transfer_pick::{There, computer, project};
use crate::model::{ControlTransfers, Peer, Permissions, ProjectId};
use crate::net::Connection;
use crate::protocol::{ProjectSummary, Request, Response};
use crate::remote_commands::pull_offers;
use crate::transfer::TransferRequest;
use anyhow::bail;
use serde_json::Value;

/// Why a program's transfer is refused while they are turned off.
pub(super) const OFF: &str = "Programs can't push, pull or compare projects through this \
                              computer's control API: \"Let programs push and pull projects\" is off in \
                              Project Transfer's Settings, under Control API. Ask the user to \
                              turn it on.";

/// What `reach_for_transfer` finds: the connection to the other
/// computer, the transfer and its name, and that computer's projects.
type Found = (Connection, Job, TransferRequest, Vec<ProjectSummary>);

/// What a paired computer said of itself just now, over the connection
/// that asked.
pub(super) struct Reached {
    pub(super) conn: Connection,
    pub(super) allows: Permissions,
    pub(super) projects: Vec<ProjectSummary>,
    /// The projects it lets this computer pull through `Pull files`.
    pub(super) pull_offers: Vec<ProjectId>,
    pub(super) push_offers: Vec<ProjectId>,
}

impl Core {
    /// The refusal for a program's transfer, while they are turned off.
    pub(super) async fn transfers_off(&self) -> Option<Reply> {
        let setting = self.shared.settings.read().await.control_transfers;
        (setting == ControlTransfers::Off).then(|| Reply::error(403, OFF))
    }

    pub(super) async fn transfer_reply(&self, body: &[u8]) -> Reply {
        if let Some(off) = self.transfers_off().await {
            return off;
        }
        let ask = match TransferBody::read(body) {
            Ok(ask) => ask,
            Err(reply) => return reply,
        };
        // The program's time is for all of it, as for a run.
        let by = tokio::time::Instant::now() + ask.timeout;
        let peer = {
            let peers = self.shared.peers.read().await;
            match computer(&peers, ask.computer.as_deref()) {
                Ok(peer) => peer.clone(),
                Err(reply) => return reply,
            }
        };
        let reached = tokio::time::timeout_at(by, self.reach_for_transfer(&ask, &peer)).await;
        let (conn, job, req, theirs) = match reached {
            Ok(Ok(found)) => found,
            Ok(Err(reply)) => return reply,
            Err(_) => {
                return Reply::error(
                    504,
                    format!(
                        "{} hadn't answered when your {} ran out, so nothing was {}. Allow \
                         more time with \"timeout_seconds\".",
                        peer.name,
                        seconds(ask.timeout),
                        done(ask.direction)
                    ),
                );
            }
        };
        let asked = Asked {
            req,
            theirs,
            timeout: ask.timeout,
            by,
            only: ask.only,
        };
        ask.length.of(self.for_program(job, conn, asked).await)
    }

    /// Connects to `peer` and hears what it lets this computer do now.
    pub(super) async fn reach(&self, peer: &Peer) -> anyhow::Result<Reached> {
        let name = &peer.name;
        let mut conn = self.connect(peer.id).await?;
        let (allows, projects, offered) = match conn.request(&Request::Status).await? {
            Response::Status {
                allows,
                projects,
                remote_commands,
                ..
            } => (allows, projects, remote_commands),
            Response::Refused { reason } => bail!("{reason}"),
            _ => bail!(
                "{name} answered the status request with something else. Update Project \
                 Transfer on both computers."
            ),
        };
        let push_offers =
            crate::remote_commands::push_offers(offered.as_deref().unwrap_or_default());
        let pull_offers = pull_offers(offered.as_deref().unwrap_or_default());
        // Kept, as for a run: the list of commands goes by it too.
        self.offers(peer.id, offered);
        Ok(Reached {
            conn,
            allows,
            projects,
            pull_offers,
            push_offers,
        })
    }

    /// Connects to `peer` and hears what it lets this computer do now,
    /// and with that the transfer `ask` names, or why there is none.
    async fn reach_for_transfer(&self, ask: &TransferBody, peer: &Peer) -> Result<Found, Reply> {
        let reached = self.reach(peer).await.map_err(|e| {
            let asked = asked(ask.direction, ask.project.trim(), &peer.name);
            self.ui.warn(format!("{asked}: {e:#}"));
            Reply::error(502, format!("{e:#}"))
        })?;
        let there = There {
            allows: reached.allows,
            projects: &reached.projects,
            pull_offers: &reached.pull_offers,
            push_offers: &reached.push_offers,
            made: &self.proposals.book.lock().await.made_there(peer.id),
        };
        let here = self.shared.projects.read().await;
        let (job, req) = project(ask, peer, &here, &there)?;
        drop(here);
        Ok((reached.conn, job, req, reached.projects))
    }

    /// What can go between this computer and the paired ones, or the one
    /// that `named` names.
    pub(super) async fn projects_reply(&self, named: Option<&str>) -> Reply {
        if let Some(off) = self.transfers_off().await {
            return off;
        }
        let one = match self.one_of_the_paired(named).await {
            Ok(one) => one,
            Err(reply) => return reply,
        };
        let order: Vec<_> = self
            .shared
            .peers
            .read()
            .await
            .iter()
            .map(|p| p.id)
            .collect();
        let asked = self.ask_these(Asking::Projects, one).await;
        let unreachable: Vec<Value> = asked.silent.iter().map(|s| s.listed()).collect();
        let here = self.shared.projects.read().await.clone();
        let under = self.shared.settings.read().await.projects_folder.clone();
        let computers = asked.computers(&order);
        Reply::json(200, &listed(&here, &computers, unreachable, &under))
    }
}
