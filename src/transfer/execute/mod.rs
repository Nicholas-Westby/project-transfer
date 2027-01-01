//! Applying a confirmed preview: folders first, then files, times, removals.

use super::baseline::Settled;
use super::commands::swap_commands;
use super::continuous::Pass;
use super::home::hints_for;
use super::prepare::{check_peer, local_project};
use super::preview::{FolderPreview, Preview};
use super::projects::{StartedBy, record_transfer, wire_project};
use super::recorded::Held;
use super::theirs;
use super::{Applier, Bound, Cancelled, Progress, Summary, clear_leftovers};
use crate::manifest::{Change, Entry, Kind};
use crate::model::{Direction, FolderId};
use crate::net::{Connection, Shared};
use crate::protocol::Request;
use anyhow::Context;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;
use tracing::warn;

mod ops;
mod pass;
mod plan;
mod records;
mod report;
mod respell;
mod stream;
mod window;

use super::Op;
pub(super) use pass::execute_pass;
use plan::{content, is_dir_change, totals, written_rel};
use report::log_done;
use window::{Awaiting, Counts, unless};

pub async fn execute(
    conn: &mut Connection,
    shared: &Shared,
    preview: Preview,
    progress: UnboundedSender<Progress>,
    cancel: CancellationToken,
) -> anyhow::Result<Summary> {
    run(conn, shared, preview, progress, cancel, None).await
}

async fn run(
    conn: &mut Connection,
    shared: &Shared,
    preview: Preview,
    progress: UnboundedSender<Progress>,
    cancel: CancellationToken,
    pass: Option<&mut Pass>,
) -> anyhow::Result<Summary> {
    let started = Instant::now();
    let req = &preview.request;
    let mut event =
        shared
            .transfer_events
            .start(req.project, req.peer, req.direction, false, pass.is_some());
    let mut run = Run {
        conn,
        progress: &progress,
        cancel: &cancel,
        summary: Summary::default(),
        bytes_done: 0,
        last_progress: Instant::now(),
        direction: preview.request.direction,
        here: String::new(),
        folder: String::new(),
        no_exec: false,
        own_bit: Default::default(),
        in_flight: Default::default(),
        going: HashSet::new(),
        both: HashMap::new(),
        at: None,
        went: HashSet::new(),
        sent: HashMap::new(),
        own_times: HashMap::new(),
        pass,
    };
    let result = run.all(shared, &preview).await;
    if let Err(e) = &result {
        run.hear_out().await;
        run.keep_part(shared, &preview).await;
        run.note_part();
        // The peer works through everything already sent, and mid-file it
        // waits for the rest. It discards what it has not finished once the
        // connection ends.
        if e.is::<Cancelled>() {
            run.conn.close().await;
        }
    }
    let mut s = run.summary;
    s.took_ms = started.elapsed().as_millis() as u64;
    s.unticked = preview.counts().unticked;
    let stopped = result.is_err();
    let state = match &result {
        Err(e) if e.is::<Cancelled>() => "cancelled",
        Err(_) => "failed",
        Ok(()) if !s.failures.is_empty() => "partial",
        Ok(()) => "completed",
    };
    event.so_far(crate::net::transfer_events::Counts {
        files: s.files,
        removed: Some(s.removed),
        failed: Some(s.failures.len() as u64),
    });
    event.end(state);
    log_done(
        run.direction,
        run.conn.peer_name(),
        &s,
        stopped,
        run.pass.is_some(),
    );
    match result {
        Ok(()) => {
            let _ = progress.send(Progress::Done(s.clone()));
            Ok(s)
        }
        Err(e) => {
            let _ = progress.send(Progress::Failed(format!("{e:#}")));
            Err(e)
        }
    }
}

struct Run<'a> {
    conn: &'a mut Connection,
    progress: &'a UnboundedSender<Progress>,
    cancel: &'a CancellationToken,
    summary: Summary,
    bytes_done: u64,
    last_progress: Instant,
    direction: Direction,
    /// The current folder as it is on this computer, for the log.
    here: String,
    /// Its name, which each of its failures is told by.
    folder: String,
    /// See `FolderPreview::no_exec`.
    no_exec: bool,
    /// The current folder's files that stay a program, or none, as they are
    /// where they go: see `FolderPreview::own_bit`.
    own_bit: BTreeSet<String>,
    /// Requests sent whose answers have not been read, oldest first.
    in_flight: std::collections::VecDeque<Awaiting>,
    /// The current folder's lines that put a file or link where the other
    /// computer has a folder, in a push. See `Awaiting::Answer::part_gone`.
    going: HashSet<String>,
    /// What both computers hold of each folder that is done.
    both: HashMap<FolderId, Settled>,
    /// The current folder, and its lines that went so far.
    at: Option<FolderId>,
    went: HashSet<String>,
    /// Its files on their way or arrived, each with its fingerprint as it was
    /// sent.
    sent: HashMap<String, u64>,
    /// Those that the disk they went to has by a time of its own, each with
    /// its fingerprint by that one.
    own_times: HashMap<String, u64>,
    /// Set for a pass of a continuous push or pull.
    pass: Option<&'a mut Pass>,
}

/// Where the current folder's files come from and go to.
enum Side {
    /// Read from here, write on the peer.
    Push(PathBuf),
    /// Read from the peer, write here.
    Pull(Applier, crate::model::ProjectId, crate::model::FolderId),
}

impl Run<'_> {
    async fn all(&mut self, shared: &Shared, preview: &Preview) -> anyhow::Result<()> {
        let req = &preview.request;
        check_peer(self.conn, req)?;
        // Held to the end, so that no push from another computer writes
        // into the same folders meanwhile.
        let _writing = match req.direction {
            Direction::Pull => {
                let name = local_project(shared, req.project).await.map(|p| p.name);
                let (writers, from) = (&shared.writers, self.conn.peer_name());
                let claim = writers.claim_pull(req.project, req.peer, from, name.as_deref())?;
                for folder in &preview.folders {
                    claim.reserve(std::path::Path::new(&folder.dest_path))?;
                }
                Some(claim)
            }
            Direction::Push => None,
        };
        if let Some(link) = &preview.link {
            link.apply(shared).await?;
        }
        let (files, bytes) = totals(preview);
        let _ = self.progress.send(Progress::Started {
            total_files: files,
            total_bytes: bytes,
        });
        self.check_cancel()?;
        let project = match req.direction {
            Direction::Pull if !preview.in_place => self.take_in_project(shared, preview).await?,
            Direction::Push | Direction::Pull => local_project(shared, req.project)
                .await
                .context("This project is no longer on this computer.")?,
        };
        let pf = shared.settings.read().await.projects_folder.clone();
        let hints = hints_for(&project, &pf, shared.home.as_deref());
        let carrier = preview.description_folder();
        for fp in &preview.folders {
            // Beginning a folder makes it there and records it as the project's.
            let idle = req.only_chosen && fp.chosen().next().is_none();
            if idle && carrier != Some(fp.folder) {
                let as_it_is = self.settled(fp, &HashSet::new());
                self.both.insert(fp.folder, as_it_is);
                continue;
            }
            let side = match req.direction {
                Direction::Push => {
                    let mut send = wire_project(&project);
                    if preview.no_commands() {
                        send.commands.clear();
                    }
                    if preview.no_description() {
                        send.description = Default::default();
                    }
                    if preview.files_only {
                        send.folders.retain(|f| f.id == fp.folder);
                    }
                    let begin = Request::BeginPush {
                        project: send,
                        folder: fp.folder,
                        expected_path: fp.dest_path.clone(),
                        home_hints: if preview.files_only {
                            HashMap::new()
                        } else {
                            hints.clone()
                        },
                        only: req.only_chosen,
                        pass: self.pass_id(),
                        bound: fp.bound == Bound::There,
                        own_times: true,
                    };
                    self.expect_ok(&begin, "the start of the push").await?;
                    Side::Push(PathBuf::from(&fp.source_path))
                }
                Direction::Pull => {
                    let root = PathBuf::from(&fp.dest_path);
                    std::fs::create_dir_all(&root)
                        .with_context(|| format!("Could not create {}", root.display()))?;
                    // Leftovers are only clutter, never sent, so failing to
                    // clear them must not stop the transfer.
                    let (at, found) = (root.clone(), fp.leftovers.clone());
                    match tokio::task::spawn_blocking(move || clear_leftovers(&at, &found)).await {
                        Ok(Ok(_)) => {}
                        Ok(Err(e)) => warn!(
                            "could not clear unfinished files in {}: {e}",
                            root.display()
                        ),
                        Err(e) => warn!(
                            "clearing unfinished files in {} stopped: {e}",
                            root.display()
                        ),
                    }
                    let applier = Applier::receiving(root, &shared.store, &project)?;
                    Side::Pull(self.for_pass(applier, fp)?, req.project, fp.folder)
                }
            };
            let before = self.summary.failures.len();
            (self.at, self.went) = (Some(fp.folder), HashSet::new());
            self.own_times.clear();
            self.folder(&side, fp).await?;
            // Every answer about the folder is in by now.
            let failed = self.summary.failures[before..].iter();
            let failed = failed.map(|f| f.rel.as_str()).collect();
            let now = self.settled(fp, &failed);
            self.both.insert(fp.folder, now);
            self.note_sent();
        }
        // General permission may have been withdrawn since the preview.
        // A scoped grant alone never permits exchanging commands.
        let files_only = preview.no_commands()
            || unless(self.cancel, theirs::status(self.conn))
                .await?
                .files_only(req.project, req.direction);
        if !files_only {
            let swap = swap_commands(self.conn, shared, req.project);
            unless(self.cancel, swap).await?;
        }
        let end = match req.direction {
            Direction::Push => Request::EndPush,
            Direction::Pull => Request::EndPull {
                project: req.project,
                files: self.all_files(),
                removed: Some(self.summary.removed),
                failed: Some(self.summary.failures.len() as u64),
                pass: self.pass_id(),
            },
        };
        self.expect_ok(&end, "the end of the transfer").await?;
        let held = Held::of(preview, std::mem::take(&mut self.both));
        let held = self.with_left_out(held);
        record_transfer(
            shared,
            req.project,
            req.peer,
            req.direction,
            self.summary.files,
            StartedBy::Here(held),
        )
        .await
    }

    async fn folder(&mut self, side: &Side, fp: &FolderPreview) -> anyhow::Result<()> {
        self.here = match side {
            Side::Push(root) => root.display().to_string(),
            Side::Pull(a, ..) => a.root().display().to_string(),
        };
        self.folder = fp.name.clone();
        self.no_exec = fp.no_exec;
        self.own_bit = fp.own_bit.difference(&fp.newer).cloned().collect();
        // A pull's own disk says how far a removal got.
        self.going = match side {
            Side::Push(_) => {
                let folders = fp.replaced.iter().filter(|r| r.was_folder);
                folders.map(|r| r.rel.clone()).collect()
            }
            Side::Pull(..) => HashSet::new(),
        };
        let before = self.summary.failures.len();
        // An unticked change leaves its path as it is on both computers.
        for c in fp.chosen().filter(|c| is_dir_change(c)) {
            let rel = written_rel(c);
            self.hold_old(side, fp, rel).await?;
            self.simple(side, rel, Op::MakeDir, Counts::Folder).await?;
        }
        for e in fp.chosen().filter_map(content) {
            self.check_cancel()?;
            match &e.kind {
                Kind::Symlink { target } => {
                    let op = Op::Symlink(target);
                    self.simple(side, &e.rel, op, Counts::File(0)).await?
                }
                _ => self.file(side, e).await?,
            }
        }
        // Content lands before times and removals, as it always has.
        self.settle_all(side).await?;
        for c in fp.chosen() {
            if let Change::TimestampOnly(Entry {
                rel,
                kind: Kind::File { mtime_ms, .. },
            }) = c
            {
                let op = Op::SetMtime(*mtime_ms);
                self.simple(side, rel, op, Counts::File(0)).await?;
            }
        }
        for c in fp.chosen() {
            let (rel, is_dir) = match c {
                Change::RemoveFile(r) => (r, false),
                Change::RemoveDir { rel, .. } => (rel, true),
                _ => continue,
            };
            self.check_cancel()?;
            // Named while it goes: with a copy kept of each of its files,
            // a folder can take a while, and nothing else moves meanwhile.
            self.tick(rel, is_dir);
            self.note_gone(c);
            let op = Op::Remove(is_dir);
            self.simple(side, rel, op, Counts::Removal).await?;
        }
        self.respell(side, fp, before).await?;
        // The next request needs its own answer, which comes after these.
        self.settle_all(side).await
    }

    fn check_cancel(&self) -> anyhow::Result<()> {
        if self.cancel.is_cancelled() {
            return Err(Cancelled.into());
        }
        Ok(())
    }
}
