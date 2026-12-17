//! The same status-only operation for the remote row and the Control API.
use super::Core;
use crate::control::commands::{Offered, pick};
use crate::control::http::Reply;
use crate::control::run::{Collected, Ended, Reached, RunBody, never_started, result};
use crate::model::{Direction, Os};
use crate::net::{Connection, Printed};
use crate::protocol::{Request, Response};
use crate::transfer::status;
use anyhow::{bail, ensure};
use serde_json::json;
use std::time::Instant;

/// Said in place of why a scan here failed, which could name a path.
const NOT_SCANNED: &str =
    "Could not check all local project folders. Check their locations and try again.";

pub(super) fn report(direction: Option<Direction>) -> Printed {
    let text = match direction {
        None => "No transfer needed.",
        Some(Direction::Push) => "Transfer needed. Likely direction is push to the other computer.",
        Some(Direction::Pull) => {
            "Transfer needed. Likely direction is pull from the other computer."
        }
    };
    Printed {
        stderr: false,
        text: text.into(),
        open: false,
    }
}

impl Core {
    pub(super) async fn status_reply(
        &self,
        ask: &RunBody,
        cmd: &Offered,
        started: Instant,
        by: tokio::time::Instant,
    ) -> Reply {
        if !ask.inputs.is_empty() {
            return Reply::error(400, "Transfer status takes no inputs.");
        }
        if let Some(off) = self.transfers_off().await {
            return off;
        }
        let failed = |e: anyhow::Error| Reply::error(502, format!("{e:#}"));
        let check = async {
            let conn = self.reach_for_run(cmd.computer).await.map_err(failed)?;
            if pick(&self.known_offers(), &ask.want)? != cmd {
                return Err(Reply::error(
                    409,
                    "The command changed. Read the command list again.",
                ));
            }
            self.check_status(conn, cmd, true).await.map_err(failed)
        };
        let record = super::PastRun::status(cmd).track(&self.ui);
        let direction = match tokio::time::timeout_at(by, check).await {
            Ok(Ok(d)) => d,
            Ok(Err(reply)) => {
                record.finish(super::Outcome::Failed);
                return reply;
            }
            Err(_) => {
                record.finish(super::Outcome::TimedOut);
                return never_started(cmd, Reached::Nothing, ask.timeout);
            }
        };
        record.finish(super::Outcome::Completed);
        if let Some(off) = self.transfers_off().await {
            return off;
        }
        let mut out = Collected::with_room(512);
        out.push(report(direction));
        let mut value = result(cmd, &out, &Ended::Exited(Some(0)), started.elapsed());
        value["transfer_needed"] = json!(direction.is_some());
        value["direction"] = json!(direction.map(|d| match d {
            Direction::Push => "push",
            Direction::Pull => "pull",
        }));
        Reply::json(200, &value)
    }

    pub(super) async fn check_status(
        &self,
        mut conn: Connection,
        cmd: &Offered,
        program: bool,
    ) -> anyhow::Result<Option<Direction>> {
        let peer = cmd.computer;
        let (project, command) = (cmd.command.project, cmd.command.id);
        let local = {
            let s = self.ui.lock();
            let offers = s
                .remote_commands
                .get(&peer)
                .ok_or_else(|| anyhow::anyhow!("Refresh the command list."))?;
            let local = s.projects.iter().find(|p| {
                s.for_project(p, offers)
                    .iter()
                    .any(|c| c.id == command && c.project == project)
            });
            if local.is_none()
                && s.projects
                    .iter()
                    .any(|p| crate::transfer::link::same_name(&p.name, &cmd.command.project_name))
            {
                bail!("More than one project may match. Give the projects distinct names.");
            }
            local.cloned()
        };
        if cmd.command.gated {
            match conn
                .request(&Request::ApproveFiles { project, command })
                .await?
            {
                Response::Ok => (),
                Response::Refused { reason } => bail!("{reason}"),
                _ => bail!("The other computer did not approve the status check."),
            }
        }
        let summary = match local {
            Some(p) => {
                let scanned = status::summarize(&self.shared, &p, peer, cmd.command.os).await;
                Some(scanned.map_err(|_| anyhow::anyhow!(NOT_SCANNED))?)
            }
            None => None,
        };
        ensure!(
            !program || self.transfers_off().await.is_none(),
            "Program transfers are off."
        );
        ensure!(
            self.shared.peers.read().await.iter().any(|p| p.id == peer),
            "The computer is no longer paired."
        );
        let request = Request::TransferStatus {
            project,
            command,
            from_os: Os::current(),
            summary,
        };
        match conn.request(&request).await? {
            Response::TransferStatus(d) => Ok(d),
            Response::Refused { reason } => bail!("{reason}"),
            _ => bail!("The other computer did not return a transfer status."),
        }
    }
}
