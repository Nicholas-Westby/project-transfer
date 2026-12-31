//! What the other computer says of itself before a transfer, and whether
//! it allows the one asked for.

use super::prepare::unexpected;
use crate::model::{CommandId, Direction, Permissions, ProjectId};
use crate::net::{Connection, NotAllowed, refused};
use crate::protocol::{ProjectSummary, Request, Response};
use crate::remote_commands::{pull_offers, push_offers};

/// How far a transfer or a compare came before it read anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Someone on the other computer has to approve it first.
    Asked,
    /// Nobody's approval is waited for, or no longer.
    Cleared,
}

/// What the other computer says of itself before a transfer.
pub(super) struct Theirs {
    pub projects: Vec<ProjectSummary>,
    allows: Permissions,
    gated: Vec<crate::protocol::RemoteCommand>,
    /// The projects whose files it lets this computer pull through Pull
    /// files, whatever `allows` says.
    pull_offers: Vec<ProjectId>,
    push_offers: Vec<ProjectId>,
    /// Whether it knows what a continuous push or pull is.
    pub continuous: bool,
}

pub(super) async fn status(conn: &mut Connection) -> anyhow::Result<Theirs> {
    match conn.request(&Request::Status).await? {
        Response::Status {
            allows,
            projects,
            remote_commands,
            continuous,
            ..
        } => Ok(Theirs {
            projects,
            allows,
            continuous,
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

/// Has the other computer's user approve `command`. That they didn't is
/// an error of its own kind, as nothing went wrong there.
async fn approved(
    conn: &mut Connection,
    project: ProjectId,
    command: CommandId,
) -> anyhow::Result<()> {
    let ask = Request::ApproveFiles { project, command };
    match conn.request(&ask).await? {
        Response::Ok => Ok(()),
        Response::Refused { reason } => Err(refused(reason)),
        other => Err(unexpected(conn, "the request for approval", other)),
    }
}

impl Theirs {
    /// The grant this transfer has to have approved first: one that needs
    /// its user's approval and that the transfer goes by. A computer that
    /// may push or pull anyway doesn't go by the grant, so its transfers
    /// ask nobody: the other computer would be asked for what it has
    /// already allowed, and a "no" there would stop a transfer it allows.
    fn to_approve(&self, project: ProjectId, direction: Direction) -> Option<CommandId> {
        if !self.files_only(project, direction) {
            return None;
        }
        let kind = match direction {
            Direction::Push => crate::remote_commands::PUSH_FILES,
            Direction::Pull => crate::remote_commands::PULL_FILES,
        };
        let granted = |c: &&crate::protocol::RemoteCommand| {
            c.project == project && c.builtin.as_deref() == Some(kind)
        };
        self.gated.iter().find(granted).map(|c| c.id)
    }

    /// Whether its user has to approve this transfer whenever it is made.
    pub fn asks_each_time(&self, project: ProjectId, direction: Direction) -> bool {
        self.to_approve(project, direction).is_some()
    }

    pub async fn approve_files(
        &self,
        conn: &mut Connection,
        project: ProjectId,
        direction: Direction,
        told: &impl Fn(Stage),
    ) -> anyhow::Result<()> {
        if let Some(command) = self.to_approve(project, direction) {
            told(Stage::Asked);
            approved(conn, project, command).await?;
        }
        told(Stage::Cleared);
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
        let allowed = match direction {
            Direction::Push => self.allows.may_push_to_me,
            Direction::Pull => self.allows.may_pull_from_me,
        };
        if allowed || self.files_only(project, direction) {
            return Ok(());
        }
        let by = name.into();
        Err(NotAllowed { by, direction }.into())
    }
}

mod look;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::RemoteCommand;
    use crate::remote_commands::{PULL_FILES, PUSH_FILES};
    use uuid::Uuid;

    /// A computer that offers both file grants of project 1, each of
    /// which needs approval, and allows `push` and `pull` besides.
    fn theirs(push: bool, pull: bool) -> Theirs {
        let grant = |n, builtin: &str| RemoteCommand {
            gated: true,
            project: Uuid::from_u128(1),
            project_name: "garden".into(),
            id: Uuid::from_u128(n),
            label: builtin.into(),
            line: String::new(),
            description: String::new(),
            input_types: Vec::new(),
            os: crate::model::Os::Linux,
            builtin: Some(builtin.into()),
            app: None,
            chain: None,
        };
        Theirs {
            projects: Vec::new(),
            allows: Permissions {
                may_push_to_me: push,
                may_pull_from_me: pull,
            },
            gated: vec![grant(7, PULL_FILES), grant(8, PUSH_FILES)],
            pull_offers: vec![Uuid::from_u128(1)],
            push_offers: vec![Uuid::from_u128(1)],
            continuous: true,
        }
    }

    #[test]
    fn approval_is_asked_only_for_a_transfer_that_goes_by_the_grant() {
        let (garden, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let by_grant = theirs(false, false);
        assert_eq!(
            by_grant.to_approve(garden, Direction::Pull),
            Some(Uuid::from_u128(7))
        );
        assert_eq!(
            by_grant.to_approve(garden, Direction::Push),
            Some(Uuid::from_u128(8))
        );
        assert_eq!(by_grant.to_approve(other, Direction::Pull), None);
        // A computer that may pull anyway asks nobody for a pull, and
        // still asks for the push it has only the grant for.
        let may_pull = theirs(false, true);
        assert_eq!(may_pull.to_approve(garden, Direction::Pull), None);
        assert_eq!(
            may_pull.to_approve(garden, Direction::Push),
            Some(Uuid::from_u128(8))
        );
        assert_eq!(theirs(true, true).to_approve(garden, Direction::Push), None);
    }
}
