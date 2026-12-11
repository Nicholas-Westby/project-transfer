//! `Pull files` run for a program through the control API: the command
//! is found and the pull asked for here, and run as any transfer for a
//! program is (`control_unattended.rs`).

use super::Core;
use super::control_unattended::Asked;
use crate::control::commands::{Offered, inputs_for, pick};
use crate::control::http::Reply;
use crate::control::job::Job;
use crate::control::run::{Reached, RunBody, never_started};
use crate::model::Direction;
use crate::net::Connection;
use crate::protocol::{ProjectSummary, Request, Response};
use crate::remote_commands::PULL_FILES;
use crate::transfer::{TransferRequest, link};
use anyhow::bail;
use std::time::Instant;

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
        if let Some(off) = self.transfers_off().await {
            return off;
        }
        let reached = tokio::time::timeout_at(by, self.reach_for_pull(ask, &mut cmd)).await;
        let (conn, req, theirs) = match reached {
            Ok(Ok(found)) => found,
            Ok(Err(reply)) => return reply,
            Err(_) => return never_started(&cmd, Reached::Nothing, ask.timeout),
        };
        let job = Job::of_pull_files(&cmd);
        let asked = Asked {
            req,
            theirs,
            timeout: ask.timeout,
            started,
            by,
        };
        self.for_program(job, conn, asked).await
    }
}

impl Core {
    /// Connects to the computer that keeps `cmd` and hears what it offers
    /// now, as `run_found` does: `cmd` becomes the command as it is then.
    /// With it, the pull to ask for: into the project here that a transfer
    /// matches with that computer's, and that computer's projects.
    async fn reach_for_pull(
        &self,
        ask: &RunBody,
        cmd: &mut Offered,
    ) -> Result<(Connection, TransferRequest, Vec<ProjectSummary>), Reply> {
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
        drop(local);
        Ok((conn, req, theirs))
    }
}
