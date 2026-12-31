//! A transfer that another computer makes by a command alone, Pull files
//! or Push files, for that command's history.

use super::{Ctx, SessionState, ended};
use crate::core::Outcome;
use crate::model::{CommandId, InstanceId, ProjectId};
use crate::net::NetEvent;
use std::time::Instant;
use tokio::sync::mpsc::UnboundedSender;

/// One such transfer, from its first file or folder on. One that breaks
/// off has nobody to end it: its connection goes, or another transfer
/// takes its place. So it is told of when this is dropped.
pub(in crate::net) struct GrantUse {
    events: UnboundedSender<NetEvent>,
    project: ProjectId,
    command: CommandId,
    peer: InstanceId,
    /// None for a pull that read no file.
    began: Option<Instant>,
    outcome: Outcome,
}

impl GrantUse {
    /// None for a computer with general permission, which needs no command
    /// to transfer. Only what a scoped grant or an approved request lets
    /// it do is a use of one.
    pub(super) async fn of(
        ctx: &Ctx<'_>,
        state: &SessionState,
        project: ProjectId,
        kind: &str,
        began: Option<Instant>,
    ) -> Option<Self> {
        if !ctx.by_offer && state.approved.is_none() {
            return None;
        }
        let peer = ctx.peer.id;
        let projects = ctx.shared.projects.read().await;
        let command = crate::net::offer::grant(&projects, state, project, peer, kind)?;
        let approved = state.approved.as_ref();
        let approved = approved.is_some_and(|a| a.command.id == command);
        (ctx.by_offer || approved).then(|| Self {
            events: ctx.shared.events.clone(),
            project,
            command,
            peer,
            began,
            outcome: Outcome::Stopped,
        })
    }

    /// The other computer said that it is over.
    pub(in crate::net) fn end(mut self, failed: bool) {
        self.outcome = ended(failed);
    }
}

impl Drop for GrantUse {
    fn drop(&mut self) {
        let _ = self.events.send(NetEvent::UsedGrant {
            project: self.project,
            command: self.command,
            peer: self.peer,
            outcome: self.outcome,
            took: self.began.map(|at| at.elapsed()),
        });
    }
}
