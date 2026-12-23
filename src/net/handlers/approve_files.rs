//! A gated project grant covers the preview and its transfer on this
//! connection only. The live grant and folder locations still have to match.
use super::{Ctx, SessionState, refused};
use crate::core::Approval;
use crate::model::{CommandId, ProjectId};
use crate::net::NetEvent;
use crate::protocol::Response;
use crate::remote_commands::{self, PULL_FILES, PUSH_FILES};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

pub(super) async fn ask(
    ctx: &Ctx<'_>,
    state: &mut SessionState,
    stream: &mut (impl AsyncRead + Unpin),
    project: ProjectId,
    command: CommandId,
) -> anyhow::Result<Response> {
    let who = ctx.peer;
    state.approved = None;
    let ask = {
        let all = ctx.shared.projects.read().await;
        let found = remote_commands::to_run(&all, project, command, who.id);
        let Some((p, c)) = found.filter(|(_, c)| {
            remote_commands::gated(c)
                && matches!(
                    remote_commands::builtin(c),
                    Some(
                        PULL_FILES
                            | PUSH_FILES
                            | remote_commands::TRANSFER_STATUS
                            | remote_commands::COMPARE_PROJECT
                    )
                )
        }) else {
            return Ok(refused(
                "That gated file transfer is no longer available. Refresh the command list.",
            ));
        };
        Arc::new(Approval::new(who.id, &who.name, p, c))
    };
    let (reply, answer) = oneshot::channel();
    let _ = ctx
        .shared
        .events
        .send(NetEvent::ApproveFiles(ask.clone(), reply));
    let mut gone = [0; 1];
    let result = tokio::select! {
        r = answer => r,
        _ = stream.read(&mut gone) => anyhow::bail!("The peer left while waiting for approval."),
    };
    Ok(match result {
        Ok(Ok(())) => {
            state.approved = Some(ask);
            Response::Ok
        }
        Ok(Err(why)) => refused(why),
        Err(_) => refused("The host could not take the request. Try again."),
    })
}

/// A peer with general permission need not run a command to transfer.
/// Attribute only uses of a scoped grant or an approved request.
pub(super) async fn used(
    ctx: &Ctx<'_>,
    state: &SessionState,
    project: ProjectId,
    kind: &str,
    failed: bool,
    took: Option<Duration>,
) {
    if !ctx.by_offer && state.approved.is_none() {
        return;
    }
    let peer = ctx.peer.id;
    let projects = ctx.shared.projects.read().await;
    if let Some(command) = crate::net::offer::grant(&projects, state, project, peer, kind)
        && (ctx.by_offer
            || state
                .approved
                .as_ref()
                .is_some_and(|a| a.command.id == command))
    {
        let _ = ctx.shared.events.send(NetEvent::UsedGrant {
            project,
            command,
            peer,
            failed,
            took,
        });
    }
}
