//! The source side of a pull.

use super::{Ctx, GrantUse, SessionState, refused, stored_root};
use crate::logging::one_line;
use crate::manifest::{is_exec, mtime_ms};
use crate::model::{Direction, FolderId, ProjectId};
use crate::net::NetEvent;
use crate::net::continuous::{Came, PassHere, Paths};
use crate::net::transfer_events::{Active, Counts};
use crate::protocol::{Response, write_msg};
use crate::remote_commands::PULL_FILES;
use crate::transfer::projects::{StartedBy, record_transfer};
use crate::transfer::safe_join;
use anyhow::bail;
use std::fs::Metadata;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use tokio::fs::File;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tracing::{debug, info, warn};
use uuid::Uuid;

pub struct Pull {
    event: Active,
    project: ProjectId,
    /// None for a computer that may pull whatever it likes, and for a pass.
    used: Option<GrantUse>,
    /// Set for a pass of a continuous pull that is on here.
    pass: Option<Arc<Came>>,
}

/// Counts a file to the pull that asks for it, which begins with its first.
pub(super) async fn asked(
    ctx: &Ctx<'_>,
    state: &mut SessionState,
    project: ProjectId,
    folder: FolderId,
    rel: &str,
) {
    if state.pull.as_ref().is_none_or(|p| p.project != project) {
        let began = Some(Instant::now());
        // A continuous pull is one use of it, for as long as it is on. Its
        // passes scan for themselves, and nothing else does.
        let looked = state.scanned.keys().any(|(p, _)| *p == project);
        let on = || ctx.shared.continuous.pull(ctx.peer.id, project, None);
        let pass = looked.then(on).flatten();
        let used = match &pass {
            Some(_) => None,
            None => GrantUse::of(ctx, state, project, PULL_FILES, began).await,
        };
        let pull = Pull {
            event: started(ctx, project, pass.is_some()),
            project,
            used,
            pass,
        };
        state.pull = Some(pull);
    }
    if let Some(Pull { pass: Some(p), .. }) = &state.pull {
        p.came(folder, rel);
    }
}

fn started(ctx: &Ctx<'_>, project: ProjectId, continuous: bool) -> Active {
    let events = &ctx.shared.transfer_events;
    events.start(project, ctx.peer.id, Direction::Pull, true, continuous)
}

/// Replies `FileHeader` then exactly `size` raw bytes, or `Refused`.
pub async fn get_file<S: AsyncRead + AsyncWrite + Unpin>(
    ctx: &Ctx<'_>,
    stream: &mut S,
    project: ProjectId,
    folder: FolderId,
    rel: &str,
) -> anyhow::Result<()> {
    let (root, opened) = open_in_folder(ctx, project, folder, rel).await;
    let (file, meta) = match opened {
        Ok(x) => x,
        Err(reason) => {
            // The computer pulling lists it only until its summary closes.
            let (peer, why) = (&ctx.peer.name, one_line(&reason));
            match &root {
                Some(root) => warn!(
                    "could not send {rel:?} from {} to {peer}: {why}",
                    root.display()
                ),
                None => warn!("could not send {rel:?} to {peer}: {why}"),
            }
            return write_msg(stream, &refused(reason)).await;
        }
    };
    let size = meta.len();
    let header = Response::FileHeader {
        size,
        mtime_ms: mtime_ms(&meta),
        exec: is_exec(&meta),
    };
    write_msg(stream, &header).await?;
    let sent = tokio::io::copy(&mut file.take(size), stream).await?;
    stream.flush().await?;
    if sent != size {
        // The header promised more bytes than there are; the stream cannot
        // be resynchronised, so end the connection.
        bail!("\"{rel}\" shrank while it was being sent");
    }
    Ok(())
}

/// A file in a folder this computer has set up, opened for a paired
/// computer: never through a link and never outside the folder. Comes with
/// the folder, when there is one, for the log; the error is worded for that
/// computer.
pub(super) async fn open_in_folder(
    ctx: &Ctx<'_>,
    project: ProjectId,
    folder: FolderId,
    rel: &str,
) -> (Option<PathBuf>, Result<(File, Metadata), String>) {
    let me = ctx.shared.settings.read().await.name.clone();
    let root = stored_root(ctx.shared, project, folder).await;
    let opened = async {
        let root = root
            .as_ref()
            .ok_or_else(|| format!("{me} has no folder set up for this project."))?;
        ctx.shared
            .store
            .recovery
            .check_root(root)
            .map_err(|e| e.to_string())?;
        let path = safe_join(root, rel).map_err(|e| e.to_string())?;
        let not_file = || format!("\"{rel}\" is not a file on {me}.");
        let meta = std::fs::symlink_metadata(&path).map_err(|_| not_file())?;
        if meta.file_type().is_symlink() {
            return Err(format!(
                "\"{rel}\" is a link on {me}, not a file, so it can't be read."
            ));
        }
        if !meta.is_file() {
            return Err(not_file());
        }
        let file = File::open(&path)
            .await
            .map_err(|e| format!("Could not open \"{rel}\" on {me}: {e}"))?;
        let meta = file.metadata().await.map_err(|e| e.to_string())?;
        Ok((file, meta))
    }
    .await;
    (root, opened)
}

/// The end of a pull that brought so many files, `pass` being the
/// continuous pull that it says it is one of.
pub(super) async fn end(
    ctx: &Ctx<'_>,
    state: &mut SessionState,
    project: ProjectId,
    mut counts: Counts,
    pass: Option<Uuid>,
) -> Response {
    let here = &ctx.shared.continuous;
    let on = |id| Some((id, here.pull(ctx.peer.id, project, Some(id))?));
    let pass = pass.and_then(on);
    let (used, event) = match state.pull.take().filter(|p| p.project == project) {
        Some(pull) => (pull.used, Some(pull.event)),
        // A pull that only removes files never asks for one.
        None if pass.is_some() => (None, None),
        None => {
            let used = GrantUse::of(ctx, state, project, PULL_FILES, None).await;
            (used, None)
        }
    };
    let of_pass = pass.is_some();
    let files = counts.files;
    let (files, pass) = match pass {
        Some((id, asked)) => {
            let asked = asked.take();
            // It is added up in the bar here, so it is held to what was
            // asked for, also by a pass that broke off.
            let files = files.min(asked.files);
            // Which of them didn't arrive isn't said, only how many did.
            let all = asked.paths.0.len() as u64 == files;
            let paths = if all { asked.paths } else { Paths::default() };
            (files, Some(PassHere { id, paths }))
        }
        None => (files, None),
    };
    let response = record(ctx, project, files, pass).await;
    let done = matches!(response, Response::Ok);
    // With no such project here it ends nothing, and is told of nowhere.
    let event = event.or_else(|| done.then(|| started(ctx, project, of_pass)));
    if let Some(mut event) = event {
        let state = match counts.failed {
            _ if !done => "failed",
            Some(1..) => "partial",
            _ => "completed",
        };
        counts.files = files;
        event.so_far(counts);
        event.end(state);
    }
    if let Some(used) = used {
        used.end(!done);
    }
    response
}

async fn record(ctx: &Ctx<'_>, project: ProjectId, files: u64, pass: Option<PassHere>) -> Response {
    let started = StartedBy::Peer;
    match record_transfer(
        ctx.shared,
        project,
        ctx.peer.id,
        Direction::Pull,
        files,
        started,
    )
    .await
    {
        Ok(()) => {
            match pass {
                Some(_) => debug!("{} pulled {files} files in a pass", ctx.peer.name),
                None => info!("{} pulled {files} files", ctx.peer.name),
            }
            let sent = NetEvent::Sent {
                project,
                files,
                pass,
            };
            let _ = ctx.shared.events.send(sent);
            Response::Ok
        }
        Err(e) => refused(format!("{e:#}")),
    }
}
