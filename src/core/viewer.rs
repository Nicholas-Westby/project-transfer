//! The file viewer from the UI's side: reading both copies of a file in
//! the background and handing the window what to draw.

use super::peers::NOT_PAIRED;
use super::{Core, TransferState, lock};
use crate::net::{At, Connection, PartError, may_ask};
use crate::pictures::still::Ask;
use crate::protocol::{MAX_PART, Request};
use crate::remote_commands::pull_offers;
use crate::viewer::media::{MOST_THERE, still_from, worth_all};
use crate::viewer::{Copies, FileAsk, FileView, Got, Opener, Shown, read_local, while_awaited};
use std::sync::Arc;
use std::sync::atomic::Ordering;

impl Core {
    /// Shows the viewer for `ask` at once, and its copies once read.
    pub(super) fn open_file(&self, ask: FileAsk) {
        let opened = self.opened.fetch_add(1, Ordering::Relaxed) + 1;
        let view = FileView {
            ask: ask.clone(),
            opened,
            shown: None,
        };
        let opens = self.ui.update(|s| {
            // A preview came over the page just as something on it was clicked.
            let page = matches!(ask.opener, Opener::Page(_));
            let under = page && matches!(s.transfer, TransferState::Ready(_));
            if !under {
                s.file_view = Some(view);
            }
            !under
        });
        if !opens {
            return;
        }
        let core = self.clone();
        let read = tokio::spawn(async move {
            let shown = core.read_both(&ask, opened).await;
            core.show(opened, shown);
        });
        // The read before this one is for a viewer that is gone.
        if let Some(before) = lock(&self.viewer).replace(read.abort_handle()) {
            before.abort();
        }
    }

    /// Hands the window what to draw for opening number `opened`.
    pub(super) fn show(&self, opened: u64, shown: Shown) {
        self.ui.update(|s| {
            // Closed, or another file opened, while this one was read.
            if let Some(v) = s.file_view.as_mut().filter(|v| v.opened == opened) {
                v.shown = Some(Arc::new(shown));
            }
        });
    }

    /// Shows the copy here while the other computer's is on its way.
    async fn show_early(&self, opened: u64, here: Option<Result<Got, String>>) {
        let build = tokio::task::spawn_blocking(move || Shown::of(here, None));
        if let Ok(mut shown) = build.await {
            shown.waiting = true;
            self.show(opened, shown);
        }
    }

    pub(super) fn close_file(&self) {
        self.stop_viewer();
        self.ui.update(|s| s.file_view = None);
    }

    /// Stops the viewer's read, so a computer that stopped answering holds
    /// no connection open after the viewer is gone.
    pub(super) fn stop_viewer(&self) {
        if let Some(read) = lock(&self.viewer).take() {
            read.abort();
        }
    }

    /// Reads both copies at the same time, then lines them up off the
    /// runtime's workers, since that can take a moment.
    async fn read_both(&self, ask: &FileAsk, opened: u64) -> Shown {
        let here = async {
            if !ask.copies.here() {
                return None;
            }
            let FileAsk {
                local_root: root,
                rel,
                opener,
                ..
            } = ask.clone();
            // Dropped once its viewer is gone.
            let read = while_awaited(move |wanted| {
                let user = Ask::USER;
                read_local(&root, &rel, opener, Ask { wanted, ..user })
            });
            let read = Some(read.await.unwrap_or_else(|e| {
                Err(format!(
                    "Reading the copy here stopped unexpectedly ({e}). Close this and try again."
                ))
            }));
            if ask.copies == Copies::Both {
                self.show_early(opened, read.clone()).await;
            }
            read
        };
        let there = async {
            if !ask.copies.there() {
                return None;
            }
            Some(self.read_there(ask).await)
        };
        let (here, there) = tokio::join!(here, there);
        let build = tokio::task::spawn_blocking(move || Shown::of(here, there));
        build.await.unwrap_or_else(|e| {
            let why = format!(
                "Lining the copies up stopped unexpectedly ({e}). Close this and try again."
            );
            Shown::of(Some(Err(why)), None)
        })
    }

    async fn read_there(&self, ask: &FileAsk) -> Result<Got, String> {
        let peer = self
            .shared
            .peers
            .read()
            .await
            .iter()
            .find(|p| p.id == ask.peer)
            .cloned()
            .ok_or(NOT_PAIRED)?;
        let name = &peer.name;
        let read = Request::ReadFile {
            project: ask.project,
            folder: ask.folder,
            rel: ask.rel.clone(),
            max: MAX_PART,
            from: 0,
        };
        // Asking for what it won't share only fills its activity with
        // warnings. Pull files shares the one project whatever else it
        // allows.
        let offered = {
            let s = self.ui.lock();
            let all = s.remote_commands.get(&ask.peer);
            pull_offers(all.map(Vec::as_slice).unwrap_or_default()).contains(&ask.project)
        };
        if !may_ask(&read, peer.granted) && !offered {
            return Err(format!(
                "{name} doesn't let this computer pull from it, so its copy can't be shown. \
                 Allow pulling for it on {name} to see it here."
            ));
        }
        let mut conn = self
            .connect(ask.peer)
            .await
            .map_err(|e| format!("Could not read the copy on {name}: {e:#}"))?;
        let got = copy_there(&mut conn, ask).await;
        conn.close().await;
        got.map_err(|e| e.sentence(name))
    }
}

/// Reads as much of the other computer's copy as it takes to show it: the
/// start of a text, all of a picture, and for what this app can't read a
/// still, which only that computer can make.
pub(super) async fn copy_there(conn: &mut Connection, ask: &FileAsk) -> Result<Got, PartError> {
    let at = At {
        project: ask.project,
        folder: ask.folder,
        rel: &ask.rel,
    };
    let mut part = conn.read_part(at, MAX_PART).await?;
    // It is asked for its version only where that matters.
    let mut newer = None;
    if worth_all(&part, MOST_THERE) {
        let sends = conn.shows_pictures().await?;
        if sends {
            conn.read_rest(at, &mut part).await?;
        }
        newer = Some(sends);
    }
    let got = while_awaited(move |wanted| Got::of_wanted(part, wanted));
    let got = got.await.map_err(|e| PartError::Failed(e.into()))?;
    let Some(kind) = got.lacks_still() else {
        return Ok(got);
    };
    let newer = match newer {
        Some(newer) => newer,
        None => conn.shows_pictures().await?,
    };
    if !newer {
        return Ok(got.from_older());
    }
    let Some(still) = conn.read_still(at).await? else {
        return Ok(got);
    };
    let read = tokio::task::spawn_blocking(move || still_from(still, kind));
    let still = read.await.map_err(|e| PartError::Failed(e.into()))?;
    Ok(got.with(still))
}
