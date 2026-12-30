//! Status permission never authorizes reading or writing individual paths.
use super::{Ctx, SessionState, refused};
use crate::model::{CommandId, Os, Project, ProjectId};
use crate::protocol::Response;
use crate::remote_commands::{self, COMPARE_PROJECT, TRANSFER_STATUS};
use crate::transfer::inventory::Unfit;
use crate::transfer::status::{self, Summary};
use std::time::Duration;

/// Said of a scan that failed for a reason that could name a path, or
/// tell more of the copy than the check is for. The host's log has the
/// scan's own words.
const UNREAD: &str = "The host could not read all of the project's folders: a folder may be \
                      missing there, or a file in one could not be read. The host's log says \
                      more (Settings, Open log folder).";

pub(super) enum Check {
    Compare,
    Status(Option<Summary>),
}

pub(super) async fn check(
    ctx: &Ctx<'_>,
    state: &mut SessionState,
    project: ProjectId,
    command: CommandId,
    os: Os,
    check: Check,
) -> Response {
    const GONE: &str = "This check is no longer available. Refresh the command list.";
    let kind = match check {
        Check::Compare => COMPARE_PROJECT,
        Check::Status(_) => TRANSFER_STATUS,
    };
    let approved = state.approved.take();
    let permitted = |all: &[Project]| {
        remote_commands::to_run(all, project, command, ctx.peer.id)
            .filter(|(p, c)| {
                remote_commands::builtin(c) == Some(kind)
                    && (!remote_commands::gated(c)
                        || approved
                            .as_ref()
                            .is_some_and(|a| a.peer == ctx.peer.id && a.unchanged(p, c, None)))
            })
            .map(|(p, c)| (p.clone(), c.clone()))
    };
    let starting = ctx.shared.starts.gate.lock().await;
    let Some((p, c)) = permitted(&ctx.shared.projects.read().await) else {
        return refused(GONE);
    };
    let compare = kind == COMPARE_PROJECT;
    let started = match ctx.shared.starts.scan(project, &c) {
        Ok(at) => at,
        Err(why) => return refused(why),
    };
    drop(starting);
    let used = |failed| used(ctx, project, command, failed, started.elapsed());
    let scanned = status::summarize(ctx.shared, &p, ctx.peer.id, os, compare).await;
    let (host, inventory) = match scanned {
        Ok(found) => found,
        Err(e) => {
            // This computer's user set the check up, so its history says
            // that one asked for didn't end well, and its log says why.
            used(true);
            let why = format!("{e:#}");
            let why = crate::logging::one_line(&why);
            tracing::warn!("could not read {:?} for {}: {why}", p.name, ctx.peer.name);
            return refused(unread(&e, compare));
        }
    };
    let paired = ctx
        .shared
        .peers
        .read()
        .await
        .iter()
        .any(|other| other.id == ctx.peer.id && other.fingerprint == ctx.peer.fingerprint);
    if !paired || permitted(&ctx.shared.projects.read().await).is_none_or(|(now, _)| now != p) {
        return refused(GONE);
    }
    used(false);
    match (check, inventory) {
        (Check::Status(caller), _) => {
            Response::TransferStatus(status::direction(caller.as_ref(), &host))
        }
        (Check::Compare, Some(inventory)) => Response::Compared(inventory),
        (Check::Compare, None) => refused(UNREAD),
    }
}

/// What the computer that asked is told of a scan that failed. A
/// comparison is told the reason that names no path (`Unfit`). Transfer
/// status is for a direction and no more, so it hears only that the scan
/// failed: that a file here is open just now, say, is more than its user
/// was told a ticked computer learns. Why else a scan failed could name a
/// path, so that stays here for either.
fn unread(e: &anyhow::Error, compare: bool) -> String {
    match e.downcast_ref::<Unfit>() {
        Some(unfit) if compare => unfit.said(false),
        _ => UNREAD.into(),
    }
}

fn used(ctx: &Ctx<'_>, project: ProjectId, command: CommandId, failed: bool, took: Duration) {
    let _ = ctx.shared.events.send(crate::net::NetEvent::UsedGrant {
        project,
        command,
        peer: ctx.peer.id,
        outcome: super::ended(failed),
        took: Some(took),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfer::inventory::Held;

    #[test]
    fn only_a_comparison_hears_why_a_scan_failed_and_neither_hears_a_path() {
        let busy = || anyhow::Error::new(Held("db/app.sqlite".into())).context(Unfit::InUse);
        assert_eq!(unread(&busy(), true), Unfit::InUse.said(false));
        assert_eq!(unread(&busy(), false), UNREAD);
        let gone = anyhow::anyhow!("/home/me/Dev/garden is not there");
        for compare in [true, false] {
            assert_eq!(unread(&gone, compare), UNREAD);
            assert!(!unread(&busy(), compare).contains("sqlite"));
        }
        // One sentence for every reason it stands for, spelled out here
        // so that its words are read once as a person reads them.
        assert_eq!(
            UNREAD,
            "The host could not read all of the project's folders: a folder may be missing \
             there, or a file in one could not be read. The host's log says more (Settings, \
             Open log folder)."
        );
    }
}
