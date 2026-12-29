//! The answering side of `ScratchpadFiles`: the core says whether the note
//! may come and where its files go, then they are taken in, and the core
//! adds the note once all of them came.

use super::{Ctx, refused};
use crate::manifest::{Entry, Kind};
use crate::model::InstanceId;
use crate::net::NetEvent;
use crate::protocol::{Response, write_msg};
use crate::run_files::{Unkept, Wanted, take};
use crate::scratchpad::files::Kept;
use crate::scratchpad::{Delivery, Note};
use anyhow::bail;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::oneshot;
use uuid::Uuid;

/// How long the sender gets for the next piece of a file.
const IDLE: Duration = Duration::from_secs(60);

const UNANSWERED: &str = "Scratchpad unavailable. Try again.";

/// A paired computer has a note with files to send, or one to put in the
/// place of an earlier one.
#[derive(Debug)]
pub struct NoteFiles {
    pub peer: InstanceId,
    pub fingerprint: String,
    pub note: Note,
    pub items: Vec<Entry>,
    /// The note it goes in the place of.
    pub replaces: Option<Uuid>,
    /// Where they go, if there are any, or the answer that turns the note
    /// away.
    pub room: oneshot::Sender<Result<Option<Arc<Kept>>, Box<Response>>>,
    /// Told once all of them came. Closed when they never will.
    pub came: oneshot::Receiver<()>,
    pub reply: oneshot::Sender<Response>,
}

pub(super) async fn receive<S: AsyncRead + AsyncWrite + Unpin + Send>(
    ctx: &Ctx<'_>,
    stream: &mut S,
    note: Note,
    items: Vec<Entry>,
    replaces: Option<Uuid>,
) -> anyhow::Result<()> {
    let who = &ctx.peer.name;
    let ((room, has_room), (all, came), (reply, answer)) =
        (oneshot::channel(), oneshot::channel(), oneshot::channel());
    let ask = NoteFiles {
        peer: ctx.peer.id,
        fingerprint: ctx.peer.fingerprint.clone(),
        note,
        items: items.clone(),
        replaces,
        room,
        came,
        reply,
    };
    let _ = ctx.shared.events.send(NetEvent::ScratchpadFiles(ask));
    let kept = match has_room.await {
        Ok(Ok(kept)) => kept,
        Ok(Err(no)) => return write_msg(stream, &*no).await,
        Err(_) => return write_msg(stream, &refused(UNANSWERED)).await,
    };
    write_msg(stream, &Response::TakeFiles).await?;
    let wanted: Vec<Wanted> = items
        .iter()
        .filter_map(|i| match i.kind {
            Kind::File { size, .. } => Some(Wanted {
                name: i.rel.rsplit('/').next().unwrap_or(&i.rel),
                size,
                at: kept.as_ref().map(|k| k.path.join(&i.rel)),
            }),
            _ => None,
        })
        .collect();
    let mut answer = answer;
    let taken = tokio::select! {
        taken = take(stream, &wanted, "that computer", IDLE) => taken,
        // None comes before the files, so the core lets it add no note now.
        _ = &mut answer => bail!("{who} may no longer add a note here"),
    };
    match taken {
        Ok(()) => {}
        Err(Unkept::Lost(why)) => bail!("{who} didn't send all the files of a note: {why}"),
        Err(Unkept::Refused(why)) => {
            return write_msg(stream, &Response::Scratchpad(Delivery::Refused(why))).await;
        }
    }
    // The core has it from here on, and the note goes with its files.
    drop(kept);
    let _ = all.send(());
    let answer = answer.await.unwrap_or_else(|_| refused(UNANSWERED));
    write_msg(stream, &answer).await
}
