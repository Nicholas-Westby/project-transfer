//! Status permission never authorizes reading or writing individual paths.
use super::{Ctx, SessionState, refused};
use crate::model::{CommandId, Os, Project, ProjectId};
use crate::protocol::Response;
use crate::remote_commands::{self, TRANSFER_STATUS};
use crate::transfer::status::{self, Summary};

pub(super) async fn check(
    ctx: &Ctx<'_>,
    state: &mut SessionState,
    project: ProjectId,
    command: CommandId,
    os: Os,
    caller: Option<Summary>,
) -> Response {
    const GONE: &str = "Transfer status is no longer available. Refresh the command list.";
    let approved = state.approved.take();
    let permitted = |all: &[Project]| {
        remote_commands::to_run(all, project, command, ctx.peer.id)
            .filter(|(p, c)| {
                remote_commands::builtin(c) == Some(TRANSFER_STATUS)
                    && (!remote_commands::gated(c)
                        || approved
                            .as_ref()
                            .is_some_and(|a| a.peer == ctx.peer.id && a.unchanged(p, c)))
            })
            .map(|(p, _)| p.clone())
    };
    let Some(p) = permitted(&ctx.shared.projects.read().await) else {
        return refused(GONE);
    };
    let Ok(host) = status::summarize(ctx.shared, &p, ctx.peer.id, os).await else {
        return refused(
            "The host could not check all project folders. Check their locations and try again.",
        );
    };
    let paired = ctx
        .shared
        .peers
        .read()
        .await
        .iter()
        .any(|other| other.id == ctx.peer.id && other.fingerprint == ctx.peer.fingerprint);
    if !paired || permitted(&ctx.shared.projects.read().await).as_ref() != Some(&p) {
        return refused(GONE);
    }
    let _ = ctx.shared.events.send(crate::net::NetEvent::UsedGrant {
        project,
        command,
        peer: ctx.peer.id,
        failed: false,
    });
    Response::TransferStatus(status::direction(caller.as_ref(), &host))
}
