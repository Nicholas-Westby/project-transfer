//! The receiving side of a push.

use super::push_begin::{Landing, begin};
use super::push_state::NO_PUSH;
use super::{Ctx, SessionState, refused};
use crate::logging::one_line;
use crate::model::Direction;
use crate::net::NetEvent;
use crate::net::continuous::PassHere;
use crate::protocol::{Request, Response};
use crate::transfer::home::resolve_all;
use crate::transfer::projects::{StartedBy, record_transfer};
use crate::transfer::{Op, validate_rel};
use tracing::{debug, info, warn};

pub struct Incoming<'a> {
    pub rel: &'a str,
    pub size: u64,
    pub mtime_ms: i64,
    pub exec: bool,
}

pub async fn handle(ctx: &Ctx<'_>, state: &mut SessionState, req: Request) -> Response {
    match req {
        Request::BeginPush {
            project,
            folder,
            expected_path,
            home_hints,
            only,
            pass,
            bound,
            own_times,
        } => {
            let hints = resolve_all(&home_hints, ctx.shared.home.as_deref());
            let landing = Landing {
                folder,
                expected_path: &expected_path,
                hints: &hints,
                only,
                pass,
                bound,
                own_times,
            };
            begin(ctx, state, project, landing).await
        }
        Request::EndPush => end(ctx, state).await,
        Request::MakeDir { rel } => apply(ctx, state, &rel, Op::MakeDir),
        Request::MakeSymlink { rel, target } => apply(ctx, state, &rel, Op::Symlink(&target)),
        Request::SetMtime { rel, mtime_ms } => apply(ctx, state, &rel, Op::SetMtime(mtime_ms)),
        Request::Remove { rel, is_dir } => remove(ctx, state, rel, is_dir).await,
        other => refused(format!("Unexpected request {other:?}.")),
    }
}

fn apply(ctx: &Ctx<'_>, state: &mut SessionState, rel: &str, op: Op<'_>) -> Response {
    let done = match (validate_rel(rel), &mut state.push) {
        (Err(reason), _) => Err(reason),
        (Ok(()), None) => Err(NO_PUSH.to_string()),
        (Ok(()), Some(push)) => push.apply(rel, op),
    };
    match done {
        Ok(made) => made,
        Err(reason) => refuse(ctx, state, rel, reason),
    }
}

/// With a version kept of each file a large folder takes a while, in which
/// the other computers go on being answered.
async fn remove(ctx: &Ctx<'_>, state: &mut SessionState, rel: String, is_dir: bool) -> Response {
    if let Err(reason) = validate_rel(&rel) {
        return refuse(ctx, state, &rel, reason);
    }
    let Some(mut push) = state.push.take() else {
        return refuse(ctx, state, &rel, NO_PUSH.into());
    };
    let gone = tokio::task::spawn_blocking(move || {
        let done = push.apply(&rel, Op::Remove(is_dir));
        (push, rel, done)
    });
    match gone.await {
        Ok((push, rel, done)) => {
            state.push = Some(push);
            match done {
                Ok(made) => made,
                Err(reason) => refuse(ctx, state, &rel, reason),
            }
        }
        Err(e) => refused(format!("Removing it stopped: {e}")),
    }
}

/// The computer that pushed lists a refusal only until its summary closes,
/// so each one is counted and logged here as well.
pub(super) fn refuse(
    ctx: &Ctx<'_>,
    state: &mut SessionState,
    rel: &str,
    reason: String,
) -> Response {
    let (peer, why) = (&ctx.peer.name, one_line(&reason));
    match &mut state.push {
        Some(push) => {
            push.failed += 1;
            push.tell();
            let root = push.applier.root().display();
            let line = format!("could not apply {rel:?} from {peer} to {root}: {why}");
            // A pass tries it again soon, and the computer that pushes says
            // it once.
            match push.pass.is_some() {
                true => debug!("{line}"),
                false => warn!("{line}"),
            }
        }
        None => warn!("could not apply {rel:?} from {peer}: {why}"),
    }
    refused(reason)
}

async fn end(ctx: &Ctx<'_>, state: &mut SessionState) -> Response {
    let Some(push) = state.push.take() else {
        return refused(NO_PUSH);
    };
    if let Some(why) = push.ended() {
        return refused(why);
    }
    let peer = ctx.peer.id;
    let (project, folders, failed) = (push.project, push.folders, push.failed);
    let (pass, files, removed) = match &push.pass {
        // With what one brought before it that broke off.
        Some(p) => {
            let all = p.came.take();
            let (id, paths) = (p.id, all.paths);
            (Some(PassHere { id, paths }), all.files, all.removed)
        }
        None => (None, push.files, push.removed),
    };
    let kept = push.applier.kept();
    let mb = push.bytes as f64 / 1e6;
    let secs = push.started.elapsed().as_secs_f64();
    if let Err(e) = record_transfer(
        ctx.shared,
        project,
        peer,
        Direction::Push,
        files,
        StartedBy::Peer,
    )
    .await
    {
        warn!("could not record the push: {e:#}");
    }
    let by = &ctx.peer.name;
    match (&pass, failed) {
        (Some(_), _) => {
            debug!("{by} pushed {files} files in a pass; {failed} could not be applied")
        }
        (None, 0) => info!("{by} pushed {files} files ({mb:.1} MB) in {secs:.1} s"),
        (None, _) => warn!(
            "{by} pushed {files} files ({mb:.1} MB) in {secs:.1} s; {failed} could not be applied"
        ),
    }
    if let Some(used) = push.used {
        used.end(failed != 0);
    }
    // Of this pass alone: one that broke off before it told of its own.
    let ended = if failed == 0 { "completed" } else { "partial" };
    push.event.end(ended);
    let _ = ctx.shared.events.send(NetEvent::Received {
        project,
        peer,
        files,
        folders,
        removed,
        kept,
        failed,
        pass,
    });
    Response::Ok
}
