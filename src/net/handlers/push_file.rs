//! File bodies can outlast the grant that let the push start.
use super::push::{Incoming, refuse};
use super::push_state::{NO_PUSH, OVER, hangs};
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
            Some(p) => match p.ended() {
                Some(why) => problem = Some(why.into()),
                None => match p.applier.begin_file(file.rel) {
                    Ok(f) => pending = Some(f),
                    Err(e) => problem = Some(format!("Could not write it: {e}")),
                },
            },
        }
    }
    let mut buf = vec![0u8; CHUNK];
    let mut left = file.size;
    while left > 0 {
        let n = left.min(CHUNK as u64) as usize;
        tokio::select! {
            read = stream.read_exact(&mut buf[..n]) => read?,
            // Out of step from here on, so the connection ends.
            () = hangs(state.pass()) => anyhow::bail!(OVER),
        };
        left -= n as u64;
        if let Some(p) = &mut pending
            && let Err(e) = p.write(&buf[..n])
        {
            problem = Some(format!("Could not write it: {e}"));
            pending = None;
        }
    }
    if let Some(p) = pending {
        if ctx.by_offer && !crate::net::offer::can_write(ctx.shared, state, ctx.peer.id).await {
            return Ok(refuse(ctx, state, file.rel, REVOKED.into()));
        }
        // Windows keeps no executable bit, so a file from it keeps the one
        // the copy here has.
        let exec = (state.peer_os != Some(Os::Windows)).then_some(file.exec);
        let done = match &mut state.push {
            Some(push) => push.finish(p, &file, exec),
            None => Err(NO_PUSH.into()),
        };
        match done {
            Ok(()) => return Ok(Response::Ok),
            Err(why) => problem = Some(why),
        }
    }
    let reason = problem.unwrap_or_else(|| NO_PUSH.into());
    Ok(refuse(ctx, state, file.rel, reason))
}
