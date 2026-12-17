//! The source side of a pull.

use super::{Ctx, refused, stored_root};
use crate::logging::one_line;
use crate::manifest::{is_exec, mtime_ms};
use crate::model::{Direction, FolderId, ProjectId};
use crate::net::NetEvent;
use crate::protocol::{Response, write_msg};
use crate::transfer::projects::{StartedBy, record_transfer};
use crate::transfer::safe_join;
use anyhow::bail;
use std::fs::Metadata;
use std::path::PathBuf;
use tokio::fs::File;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tracing::{info, warn};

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

pub async fn end_pull(ctx: &Ctx<'_>, project: ProjectId, files: u64) -> Response {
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
            info!("{} pulled {files} files", ctx.peer.name);
            let _ = ctx.shared.events.send(NetEvent::Sent { project });
            Response::Ok
        }
        Err(e) => refused(format!("{e:#}")),
    }
}
