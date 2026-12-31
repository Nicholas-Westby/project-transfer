//! Sync: one look at both computers decides whether to push or pull, and
//! the preview for that direction is built from what that look read.

use super::look::{For, look};
use super::prepare::{check_peer, prepare_with, unexpected};
use super::preview::{Preview, TransferRequest};
use super::sync_count::SyncChoice;
use crate::model::Direction;
use crate::net::{Connection, Shared, on_peer};
use crate::protocol::{ProjectSummary, Request, Response};
use anyhow::Context;
use tracing::info;

/// Looks at both computers' copies of the project once, picks the
/// direction with more newer changes, and builds that direction's preview
/// from the same scans. Returns the preview and why it went that way.
/// `req.direction` is ignored.
pub async fn prepare_sync(
    conn: &mut Connection,
    shared: &Shared,
    mut req: TransferRequest,
) -> anyhow::Result<(Preview, SyncChoice)> {
    check_peer(conn, &req)?;
    let theirs = both_allowed(conn).await?;
    let looked = look(conn, shared, &req, &theirs, For::default()).await?;
    let tally = looked.tally;
    let choice = SyncChoice::from_tally(tally);
    let verb = match choice.direction {
        Direction::Push => "push",
        Direction::Pull => "pull",
    };
    // So "why did it go that way?" can be answered from the log. Without
    // the last transfer to compare with, a folder infers no removals.
    info!(
        "sync with {}: {} files newer here ({} removed here), {} there ({} removed there), so \
         it will {verb}; folders compared with the last transfer: {}",
        conn.peer_name(),
        tally.here,
        tally.removed_here,
        tally.there,
        tally.removed_there,
        looked.compared
    );
    req.direction = choice.direction;
    let preview = prepare_with(conn, shared, req, looked.scans, true, |_| {}, async {})
        .await
        .with_context(|| format!("Sync chose to {verb}, and the {verb} can't start"))?;
    Ok((preview, choice))
}

/// Asks first, so a missing permission stops the sync with a clear reason.
/// Returns the other computer's projects.
async fn both_allowed(conn: &mut Connection) -> anyhow::Result<Vec<ProjectSummary>> {
    let name = conn.peer_name().to_string();
    let (allows, projects) = match conn.request(&Request::Status).await? {
        Response::Status {
            allows, projects, ..
        } => (allows, projects),
        other => return Err(unexpected(conn, "the status request", other)),
    };
    if !allows.may_push_to_me && !allows.may_pull_from_me {
        return Err(on_peer(format!(
            "{name} doesn't let this computer push to it or pull from it, which syncing needs. \
             Allow both for it on {name}, then try again."
        )));
    }
    if !allows.may_push_to_me {
        return Err(on_peer(format!(
            "{name} doesn't let this computer push to it, which syncing needs. Allow pushing for \
             it on {name}, then try again."
        )));
    }
    if !allows.may_pull_from_me {
        return Err(on_peer(format!(
            "{name} doesn't let this computer pull from it, which syncing needs. Allow pulling \
             for it on {name}, then try again."
        )));
    }
    Ok(projects)
}
