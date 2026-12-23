//! Running a compared batch: each project in turn over the connection
//! that compared them all, with progress across the whole batch.

use super::batch::answers;
use super::batch_state::{BatchStep, ItemState, Underway};
use super::progress::Pace;
use super::state::{StateHandle, TransferState};
use super::transfer_words::{done_sentence, name_list, verb};
use super::{Core, Stopped, lock};
use crate::model::Direction;
use crate::net::Connection;
use crate::transfer::{self, Preview, Progress, Summary};
use anyhow::bail;
use std::time::Instant;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio_util::sync::CancellationToken;

impl Core {
    pub(super) fn execute_batch(&self) -> anyhow::Result<()> {
        let started = Instant::now();
        let cancel = CancellationToken::new();
        let (conn, previews, generation, names) = {
            let mut slot = lock(&self.transfer);
            let Some((conn, previews)) = slot.take_batch() else {
                bail!("There is no preview to confirm. Prepare the transfer again.");
            };
            slot.cancel = Some(cancel.clone());
            let (mut files, mut total) = (0, 0);
            for p in previews.iter().flatten().filter(|p| p.does_something()) {
                let (f, b) = p.totals();
                files += f;
                total += b;
            }
            self.stop_viewer();
            self.ui.update(|s| {
                s.file_view = None;
                if let TransferState::Batch(b) = &mut s.transfer {
                    for (item, p) in b.items.iter_mut().zip(&previews) {
                        if p.as_ref()
                            .is_some_and(|p| p.all_unticked() && !p.description)
                        {
                            item.state = ItemState::LeftOut(UNTICKED.into());
                        }
                    }
                    b.step = BatchStep::Running(Underway {
                        done: 0,
                        total,
                        files,
                        current: String::new(),
                        started,
                        left: None,
                    });
                }
            });
            (conn, previews, slot.generation(), self.item_names())
        };
        let run = Run {
            conn,
            generation,
            cancel,
            started,
            names,
        };
        tokio::spawn(self.clone().run_all(run, previews));
        Ok(())
    }

    /// Runs each compared project in turn, stopping at a cancel or once
    /// the connection is lost.
    async fn run_all(self, mut run: Run, previews: Vec<Option<Preview>>) {
        let (tx, rx) = unbounded_channel();
        follow(self.ui.clone(), rx, run.started);
        let peer = run.conn.peer_name().to_string();
        let mut before = 0;
        let mut stopped_at: Option<String> = None;
        let mut skipped = Vec::new();
        for (i, preview) in previews.into_iter().enumerate() {
            let Some(preview) = preview.filter(|p| p.does_something()) else {
                continue;
            };
            let name = run.names.get(i).cloned().unwrap_or_default();
            if stopped_at.is_some() {
                self.change_batch(run.generation, |b| b.items[i].state = ItemState::NotStarted);
                skipped.push(name);
                continue;
            }
            self.change_batch(run.generation, |b| b.items[i].state = ItemState::Running);
            let (direction, link) = (preview.request.direction, preview.link.clone());
            let (project, bytes) = (preview.request.project, preview.totals().1);
            let record = self.track_files(&preview.request);
            let result = run_one(&mut run, &self, preview, &tx, before).await;
            let text = said(&name, direction, &peer, &result);
            if let Some(record) = record {
                record.said((&result).into(), text.as_str());
            }
            before += bytes;
            self.after_transfer(project, link.as_ref()).await;
            let state = match result {
                Ok(summary) => {
                    if summary.failures.is_empty() {
                        self.ui.info(text);
                    } else {
                        self.ui.warn(text);
                    }
                    ItemState::Done(summary)
                }
                Err(e) => {
                    self.ui.error(text);
                    // A refusal leaves the rest to go on; a cancel or a lost
                    // connection doesn't.
                    if run.cancel.is_cancelled() || !answers(&mut run.conn).await {
                        stopped_at = Some(name);
                    }
                    ItemState::Failed(Stopped::of(&e, true).said(&peer))
                }
            };
            self.change_batch(run.generation, |b| b.items[i].state = state);
        }
        if let (Some(at), false) = (&stopped_at, skipped.is_empty()) {
            self.ui.warn(format!(
                "The batch stopped at {at}, so {} didn't start. Transfer them again to finish.",
                name_list(&skipped)
            ));
        }
        drop(tx);
        let mut slot = lock(&self.transfer);
        slot.cancel = None;
        if slot.current(run.generation) {
            self.ui.update(|s| {
                if let TransferState::Batch(b) = &mut s.transfer {
                    b.step = BatchStep::Finished {
                        took: run.started.elapsed(),
                    };
                }
            });
        }
    }
}

/// Why a project whose lines were all unticked didn't run.
const UNTICKED: &str = "Every line was unticked, so it was left as it is.";

/// A confirmed batch on its way.
struct Run {
    conn: Connection,
    generation: u64,
    cancel: CancellationToken,
    started: Instant,
    /// Each project's name, in the batch's order.
    names: Vec<String>,
}

/// What is said of the project `name` once its transfer is over.
fn said(name: &str, way: Direction, peer: &str, result: &anyhow::Result<Summary>) -> String {
    match result {
        Ok(summary) => format!("{name}: {}", done_sentence(way, peer, summary)),
        Err(e) => {
            let (verb, why) = (verb(way, false), Stopped::of(e, true).said(peer));
            format!("{name}: the {verb} with {peer} stopped: {why}")
        }
    }
}

/// Runs one project, reporting its bytes after the `before` of the
/// projects ahead of it, so progress covers the whole batch.
async fn run_one(
    run: &mut Run,
    core: &Core,
    preview: Preview,
    tx: &UnboundedSender<Progress>,
    before: u64,
) -> anyhow::Result<Summary> {
    let (one, mut from_one) = unbounded_channel();
    let forward = async {
        while let Some(p) = from_one.recv().await {
            if let Progress::File { rel, bytes_done } = p {
                let bytes_done = before + bytes_done;
                let _ = tx.send(Progress::File { rel, bytes_done });
            }
        }
    };
    let cancel = run.cancel.clone();
    let execute = transfer::execute(&mut run.conn, &core.shared, preview, one, cancel);
    // The forwarding ends once the transfer drops its sender.
    let (result, ()) = tokio::join!(execute, forward);
    result
}

/// Keeps the batch's running state up to date until it stops sending.
fn follow(ui: StateHandle, mut rx: UnboundedReceiver<Progress>, started: Instant) {
    tokio::spawn(async move {
        let mut pace = Pace::new(started);
        while let Some(p) = rx.recv().await {
            let Progress::File { rel, bytes_done } = p else {
                continue;
            };
            let now = Instant::now();
            pace.record(now, bytes_done);
            ui.update(|s| {
                if let TransferState::Batch(b) = &mut s.transfer
                    && let BatchStep::Running(u) = &mut b.step
                {
                    u.done = bytes_done;
                    u.current = rel;
                    u.left = pace.left(now, u.total);
                }
            });
        }
    });
}
