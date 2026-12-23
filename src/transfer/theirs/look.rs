//! The approval a compare needs: where the other computer's copy can be
//! read only by a file command whose every use its user approves.

use super::{Stage, Theirs};
use crate::model::{CommandId, ProjectId};
use crate::net::Connection;
use crate::protocol::{RemoteCommand, Request, Response};
use crate::remote_commands::{PULL_FILES, PUSH_FILES};
use crate::transfer::prepare::unexpected;

impl Theirs {
    /// The grant a look at both copies has to have approved first. Either
    /// permission answers a look, and so does a grant of the project that
    /// needs no approval, since a look reads no more than a transfer reads
    /// before it starts. Only where none of those is there does it go by
    /// a grant that needs one: Pull files, or failing that Push files.
    fn to_approve_a_look(&self, project: ProjectId) -> Option<CommandId> {
        if self.allows.may_pull_from_me || self.allows.may_push_to_me {
            return None;
        }
        let asks = |kind: &str| {
            let granted =
                |c: &&RemoteCommand| c.project == project && c.builtin.as_deref() == Some(kind);
            self.gated.iter().find(granted).map(|c| c.id)
        };
        let (pull, push) = (asks(PULL_FILES), asks(PUSH_FILES));
        let free = (self.pull_offers.contains(&project) && pull.is_none())
            || (self.push_offers.contains(&project) && push.is_none());
        match free {
            true => None,
            false => pull.or(push),
        }
    }

    /// Has the other computer's user approve a compare that goes by such
    /// a grant, as `approve_files` does for a transfer. Without it that
    /// computer turns the look away in words for one it never allowed.
    pub(in crate::transfer) async fn approve_look(
        &self,
        conn: &mut Connection,
        project: ProjectId,
        told: &impl Fn(Stage),
    ) -> anyhow::Result<()> {
        if let Some(command) = self.to_approve_a_look(project) {
            told(Stage::Asked);
            let ask = Request::ApproveFiles { project, command };
            match conn.request(&ask).await? {
                Response::Ok => (),
                other => return Err(unexpected(conn, "the compare's approval", other)),
            }
        }
        told(Stage::Cleared);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Permissions;
    use uuid::Uuid;

    const GARDEN: Uuid = Uuid::from_u128(1);

    fn grant(id: u128, builtin: &str) -> RemoteCommand {
        RemoteCommand {
            gated: true,
            project: GARDEN,
            project_name: "garden".into(),
            id: Uuid::from_u128(id),
            label: builtin.into(),
            line: String::new(),
            description: String::new(),
            input_types: Vec::new(),
            os: crate::model::Os::Linux,
            builtin: Some(builtin.into()),
            chain: None,
        }
    }

    /// A computer that offers the garden's files to pull and to push, by
    /// the grants in `gated` where they need approval.
    fn theirs(gated: Vec<RemoteCommand>, push: bool, pull: bool) -> Theirs {
        Theirs {
            projects: Vec::new(),
            allows: Permissions {
                may_push_to_me: push,
                may_pull_from_me: pull,
            },
            gated,
            pull_offers: vec![GARDEN],
            push_offers: vec![GARDEN],
        }
    }

    #[test]
    fn a_look_asks_only_where_nothing_else_lets_it_read() {
        let (pull, push) = (grant(7, PULL_FILES), grant(8, PUSH_FILES));
        let both = || vec![pull.clone(), push.clone()];
        let by = |t: Theirs| t.to_approve_a_look(GARDEN);
        assert_eq!(by(theirs(both(), false, false)), Some(pull.id));
        // Either permission reads what a look reads.
        assert_eq!(by(theirs(both(), true, false)), None);
        assert_eq!(by(theirs(both(), false, true)), None);
        // So does a grant that needs no approval, of either kind.
        assert_eq!(by(theirs(vec![pull.clone()], false, false)), None);
        assert_eq!(by(theirs(vec![push.clone()], false, false)), None);
        assert_eq!(by(theirs(Vec::new(), false, false)), None);
        // Push files alone, and of another project nothing.
        let only_push = Theirs {
            pull_offers: Vec::new(),
            ..theirs(vec![push.clone()], false, false)
        };
        assert_eq!(only_push.to_approve_a_look(GARDEN), Some(push.id));
        let other = Uuid::from_u128(2);
        assert_eq!(theirs(both(), false, false).to_approve_a_look(other), None);
    }
}
