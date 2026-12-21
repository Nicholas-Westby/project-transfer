//! Built-in transfers invoked through the control API. Resolve the
//! current offer before handing off to `control_unattended.rs`.

use super::Core;
use super::control_unattended::Asked;
use crate::control::commands::{Offered, inputs_for, pick};
use crate::control::http::Reply;
use crate::control::job::Job;
use crate::control::run::{Reached, RunBody, never_started};
use crate::model::Direction;
use crate::net::Connection;
use crate::protocol::{ProjectSummary, Request, Response};
use crate::remote_commands::{PULL_FILES, PUSH_FILES};
use crate::transfer::{TransferRequest, link};
use anyhow::bail;
use std::time::Instant;

impl Core {
    /// The answer to a program that ran a built-in command: Pull files or Push files.
    pub(super) async fn builtin_reply(
        &self,
        ask: &RunBody,
        mut cmd: Offered,
        started: Instant,
        by: tokio::time::Instant,
    ) -> Reply {
        if matches!(
            cmd.command.builtin.as_deref(),
            Some(crate::remote_commands::TRANSFER_STATUS | crate::remote_commands::COMPARE_PROJECT)
        ) {
            return self.status_reply(ask, &cmd, started, by).await;
        }
        let (label, name) = (&cmd.command.label, &cmd.computer_name);
        if !matches!(
            cmd.command.builtin.as_deref(),
            Some(PULL_FILES | PUSH_FILES)
        ) {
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
        let reached = tokio::time::timeout_at(by, self.reach_for_files(ask, &mut cmd)).await;
        let (conn, req, theirs) = match reached {
            Ok(Ok(found)) => found,
            Ok(Err(reply)) => return reply,
            Err(_) => return never_started(&cmd, Reached::Nothing, ask.timeout),
        };
        let job = Job::of_builtin(&cmd);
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
    /// Both directions match the same project across computers.
    async fn reach_for_files(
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
        if now.computer != cmd.computer
            || now.command.builtin != cmd.command.builtin
            || now.command.id != cmd.command.id
            || now.command.project != cmd.command.project
        {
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
        let project = link::here_for(&local, &theirs, cmd.command.project);
        let push = cmd.command.builtin.as_deref() == Some(PUSH_FILES);
        if push && !local.iter().any(|p| p.id == project) {
            return Err(Reply::error(
                404,
                "No matching project on this computer. Set up the source project before pushing files.",
            ));
        }
        let req = TransferRequest {
            peer: cmd.computer,
            project,
            direction: if push {
                Direction::Push
            } else {
                Direction::Pull
            },
            send_everything: false,
        };
        drop(local);
        Ok((conn, req, theirs))
    }
}
