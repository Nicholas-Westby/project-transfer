//! Sending a part of a file to a paired computer that shows it, or a still
//! of it.

use super::pull::open_in_folder;
use super::{Ctx, SessionState, refused};
use crate::logging::one_line;
use crate::manifest::mtime_ms;
use crate::model::{FolderId, ProjectId};
use crate::net::StillPart;
use crate::net::peek::STILL_WAIT;
use crate::pictures::png_within;
use crate::pictures::still::{Ask, By};
use crate::protocol::{MAX_PART, Response, write_msg};
use crate::transfer::safe_join;
use crate::viewer::media::{Body, Why};
use crate::viewer::{look, while_awaited};
use anyhow::bail;
use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::fs::File;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeekExt, AsyncWrite, AsyncWriteExt, SeekFrom};
use tokio::sync::Semaphore;
use tokio::time::timeout;
use tracing::info;

/// Stills that are made at the same time, for whoever asks: each can take
/// as much memory as the largest picture that is read.
static MAKING: Semaphore = Semaphore::const_new(1);
/// How long one may take with the ones before it: a little less than the
/// asker waits, who would hear nothing of a refusal otherwise.
const ALL_WAIT: Duration = STILL_WAIT.saturating_sub(Duration::from_secs(5));

/// Replies `FilePart` and then exactly its `len` raw bytes, or `Refused`:
/// at most `max` bytes, starting `from` there. The file is checked the way
/// `GetFile` checks it.
pub async fn read_file<S: AsyncRead + AsyncWrite + Unpin>(
    ctx: &Ctx<'_>,
    state: &mut SessionState,
    stream: &mut S,
    of: (ProjectId, FolderId),
    rel: &str,
    (from, max): (u64, u64),
) -> anyhow::Result<()> {
    let Some((root, mut file, meta)) = opened(ctx, stream, of, rel).await? else {
        return Ok(());
    };
    let size = meta.len();
    let len = size.saturating_sub(from).min(max).min(MAX_PART);
    let look = (of.0, of.1, rel.to_string());
    // Each read of a file's start is a look of its own. A later part belongs
    // to the one before it, unless that was at another file.
    if from == 0 || state.looked.as_ref() != Some(&look) {
        info!(
            "{} looked at {rel:?} in {} to show it",
            ctx.peer.name,
            root.display()
        );
        state.looked = Some(look);
    }
    if from > 0 && len > 0 {
        // Further on than any file goes, a disk may refuse to.
        file.seek(SeekFrom::Start(from)).await?;
    }
    let part = Response::FilePart {
        size,
        mtime_ms: mtime_ms(&meta),
        len,
    };
    write_msg(stream, &part).await?;
    let sent = tokio::io::copy(&mut file.take(len), stream).await?;
    stream.flush().await?;
    if sent != len {
        // The answer promised more bytes than there are; the stream cannot
        // be resynchronised, so end the connection.
        bail!("\"{rel}\" shrank while it was being read");
    }
    Ok(())
}

/// Replies `Still` and then the picture, or `Refused`. The file is checked
/// the way `GetFile` checks it.
pub async fn read_still<S: AsyncRead + AsyncWrite + Unpin>(
    ctx: &Ctx<'_>,
    stream: &mut S,
    of: (ProjectId, FolderId),
    rel: &str,
) -> anyhow::Result<()> {
    let Some((root, file, _)) = opened(ctx, stream, of, rel).await? else {
        return Ok(());
    };
    let path = safe_join(&root, rel)?;
    let who = &ctx.peer.name;
    let file = file.into_std().await;
    let mut begun = false;
    let make = async {
        let turn = MAKING.acquire().await?;
        begun = true;
        info!("{who} looked at a still of {rel:?} in {}", root.display());
        // Dropped as soon as nobody waits for it.
        let made = while_awaited(move |wanted| {
            // Given back once this is done, whoever still waits by then.
            let _turn = turn;
            made(&path, file, wanted)
        });
        anyhow::Ok(made.await?)
    };
    let mut gone = [0u8; 1];
    let made = tokio::select! {
        biased;
        made = timeout(ALL_WAIT, make) => made,
        // The asker sends nothing more until it has its answer, so anything
        // read meanwhile, the end of the connection above all, means that it
        // gave up.
        _ = stream.read(&mut gone) => bail!("{who} hung up before its still was made"),
    };
    let Ok(made) = made.unwrap_or(Ok(Err(Late)))? else {
        let me = ctx.shared.settings.read().await.name.clone();
        return turned_away(ctx, stream, rel, late(&me, begun)).await;
    };
    let StillPart {
        sides,
        cut_short,
        png,
    } = made.unwrap_or_default();
    let len = png.len() as u64;
    let still = Response::Still {
        sides,
        cut_short,
        len,
    };
    write_msg(stream, &still).await?;
    stream.write_all(&png).await?;
    Ok(stream.flush().await?)
}

/// There was no time for a still.
struct Late;

/// Why there is none yet on this computer, called `me`: it is the file
/// itself that took so long if making one had `begun`.
fn late(me: &str, begun: bool) -> String {
    let why = match begun {
        true => format!("Making a preview of it on {me} took too long."),
        false => format!("{me} is busy with pictures of other files."),
    };
    format!("{why} Close this and open it again in a moment.")
}

/// The still of the file at `path`, open as `file`, for another computer.
fn made(
    path: &Path,
    file: std::fs::File,
    wanted: &dyn Fn() -> bool,
) -> Result<Option<StillPart>, Late> {
    let ask = Ask {
        by: By::Other,
        wanted,
    };
    match look(path, file, ask).map(|got| got.pane.body) {
        Ok(Body::Picture(picture)) => {
            let png = png_within(&picture, MAX_PART as usize);
            Ok(png.map(|png| StillPart {
                sides: picture.size,
                cut_short: picture.cut_short,
                png,
            }))
        }
        Ok(Body::Unshown(what)) if what.why == Why::Late => Err(Late),
        _ => Ok(None),
    }
}

/// The file `rel` of a folder, open, and where the folder is. None once
/// the other computer was told why it isn't.
async fn opened<S: AsyncWrite + Unpin>(
    ctx: &Ctx<'_>,
    stream: &mut S,
    (project, folder): (ProjectId, FolderId),
    rel: &str,
) -> anyhow::Result<Option<(PathBuf, File, Metadata)>> {
    let reason = match open_in_folder(ctx, project, folder, rel).await {
        (Some(root), Ok((file, meta))) => return Ok(Some((root, file, meta))),
        (None, Ok(_)) => bail!("a file was opened in no folder"),
        (_, Err(reason)) => reason,
    };
    turned_away(ctx, stream, rel, reason).await?;
    Ok(None)
}

/// Tells the other computer why it can't look at `rel` now.
async fn turned_away<S: AsyncWrite + Unpin>(
    ctx: &Ctx<'_>,
    stream: &mut S,
    rel: &str,
    reason: String,
) -> anyhow::Result<()> {
    // Info, not a warning: the viewer only looks, and a file can go between
    // the preview and the click.
    let (peer, why) = (&ctx.peer.name, one_line(&reason));
    info!("{peer} could not look at {rel:?}: {why}");
    write_msg(stream, &refused(reason)).await
}

#[cfg(test)]
#[path = "still_tests.rs"]
mod still_tests;
#[cfg(test)]
#[path = "peek_tests.rs"]
mod tests;
