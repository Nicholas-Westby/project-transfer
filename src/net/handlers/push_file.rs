//! File bodies can outlast the grant that let the push start.
use super::push::{Incoming, NO_PUSH, TAKEN, refuse};
use super::{Ctx, SessionState};
use crate::model::Os;
use crate::protocol::Response;
use crate::transfer::validate_rel;
use tokio::io::{AsyncRead, AsyncReadExt};

const CHUNK: usize = 256 * 1024;
const REVOKED: &str = "Push files is no longer allowed for this folder.";

/// Always reads all `size` bytes so the connection stays in step, even when
/// the file is refused. A connection that ends early drops the temp file.
pub async fn put_file<S: AsyncRead + Unpin>(
    ctx: &Ctx<'_>,
    state: &mut SessionState,
    stream: &mut S,
    file: Incoming<'_>,
) -> anyhow::Result<Response> {
    let mut problem: Option<String> = validate_rel(file.rel).err();
    let mut pending = None;
    if ctx.by_offer && !crate::net::offer::can_write(ctx.shared, state, ctx.peer.id).await {
        problem = Some(REVOKED.into());
    }
    if problem.is_none() {
        match &state.push {
            None => problem = Some(NO_PUSH.into()),
            Some(p) if !p.writing.held() => problem = Some(TAKEN.into()),
            Some(p) => match p.applier.begin_file(file.rel) {
                Ok(f) => pending = Some(f),
                Err(e) => problem = Some(format!("Could not write it: {e}")),
            },
        }
    }
    let mut buf = vec![0u8; CHUNK];
    let mut left = file.size;
    while left > 0 {
        let n = left.min(CHUNK as u64) as usize;
        stream.read_exact(&mut buf[..n]).await?;
        left -= n as u64;
        if let Some(p) = &mut pending
            && let Err(e) = p.write(&buf[..n])
        {
            problem = Some(format!("Could not write it: {e}"));
            pending = None;
        }
    }
    if let Some(p) = pending {
        if state.push.as_ref().is_none_or(|p| !p.writing.held()) {
            return Ok(refuse(ctx, state, file.rel, TAKEN.into()));
        }
        if ctx.by_offer && !crate::net::offer::can_write(ctx.shared, state, ctx.peer.id).await {
            return Ok(refuse(ctx, state, file.rel, REVOKED.into()));
        }
        // Windows keeps no executable bit, so a file from it keeps the one
        // the copy here has.
        let exec = (state.peer_os != Some(Os::Windows)).then_some(file.exec);
        match p.finish(file.mtime_ms, exec) {
            Ok(()) => {
                if let Some(push) = &mut state.push {
                    push.files += 1;
                    push.bytes += file.size;
                }
                return Ok(Response::Ok);
            }
            Err(e) => problem = Some(format!("Could not write it: {e}")),
        }
    }
    let reason = problem.unwrap_or_else(|| NO_PUSH.into());
    Ok(refuse(ctx, state, file.rel, reason))
}
