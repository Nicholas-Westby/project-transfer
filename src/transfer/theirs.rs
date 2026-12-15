//! What the other computer says of itself before a transfer, and whether
//! it allows the one asked for.

use super::prepare::unexpected;
use crate::model::{Direction, Permissions, ProjectId};
use crate::net::{Connection, on_peer};
use crate::protocol::{ProjectSummary, Request, Response};
use crate::remote_commands::{pull_offers, push_offers};

/// What the other computer says of itself before a transfer.
pub(super) struct Theirs {
    pub projects: Vec<ProjectSummary>,
    allows: Permissions,
    gated: Vec<crate::protocol::RemoteCommand>,
    /// The projects whose files it lets this computer pull through Pull
    /// files, whatever `allows` says.
    pull_offers: Vec<ProjectId>,
    push_offers: Vec<ProjectId>,
}

pub(super) async fn status(conn: &mut Connection) -> anyhow::Result<Theirs> {
    match conn.request(&Request::Status).await? {
        Response::Status {
            allows,
            projects,
            remote_commands,
            ..
        } => Ok(Theirs {
            projects,
            allows,
            gated: remote_commands
                .iter()
                .flatten()
                .filter(|c| c.gated && c.builtin.is_some())
                .cloned()
                .collect(),
            push_offers: push_offers(remote_commands.as_deref().unwrap_or_default()),
            pull_offers: pull_offers(&remote_commands.unwrap_or_default()),
        }),
        other => Err(unexpected(conn, "the status request", other)),
    }
}

impl Theirs {
    pub async fn approve_files(
        &self,
        conn: &mut Connection,
        project: ProjectId,
        direction: Direction,
    ) -> anyhow::Result<()> {
        let kind = match direction {
            Direction::Push => crate::remote_commands::PUSH_FILES,
            Direction::Pull => crate::remote_commands::PULL_FILES,
        };
        if let Some(c) = self
            .gated
            .iter()
            .find(|c| c.project == project && c.builtin.as_deref() == Some(kind))
        {
            let ask = Request::ApproveFiles {
                project,
                command: c.id,
            };
            match conn.request(&ask).await? {
                Response::Ok => (),
                other => return Err(unexpected(conn, "the file transfer approval", other)),
            }
        }
        Ok(())
    }
    /// Whether this direction relies on a project grant alone.
    pub fn files_only(&self, project: ProjectId, dir: Direction) -> bool {
        match dir {
            Direction::Push => !self.allows.may_push_to_me && self.push_offers.contains(&project),
            Direction::Pull => !self.allows.may_pull_from_me && self.pull_offers.contains(&project),
        }
    }

    /// Fails with a clear reason, before anything is compared, when the
    /// other computer doesn't allow the transfer. `project` is its id for
    /// the project.
    pub fn check(
        &self,
        name: &str,
        direction: Direction,
        project: ProjectId,
    ) -> anyhow::Result<()> {
        if self.files_only(project, direction) {
            return Ok(());
        }
        match direction {
            Direction::Push if !self.allows.may_push_to_me => Err(on_peer(format!(
                "{name} doesn't let this computer push to it. Allow pushing for it on {name}, then try again."
            ))),
            Direction::Pull if !self.allows.may_pull_from_me => Err(on_peer(format!(
                "{name} doesn't let this computer pull from it. Allow pulling for it on {name}, then try again."
            ))),
            _ => Ok(()),
        }
    }
}
