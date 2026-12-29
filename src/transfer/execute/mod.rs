//! Applying a confirmed preview: folders first, then files, times, removals.

use super::baseline;
use super::commands::swap_commands;
use super::home::{hints_for, resolve};
use super::prepare::{check_peer, local_project, unexpected};
use super::preview::{FolderPreview, Preview};
use super::projects::{StartedBy, adopt, record_transfer, update_projects, wire_project};
use super::theirs;
use super::{Applier, Cancelled, Progress, Summary, clear_leftovers};
use crate::manifest::{Change, Entry, Kind};
use crate::model::{Direction, Folder, Project};
use crate::net::{Connection, Shared};
use crate::protocol::{Request, Response};
use anyhow::Context;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;
use tracing::warn;

mod ops;
mod plan;
mod report;
mod respell;
mod stream;
mod window;

use super::Op;
use plan::{content, is_dir_change, totals, written_rel};
use report::log_done;
use window::{Awaiting, Counts};

pub async fn execute(
    conn: &mut Connection,
    shared: &Shared,
    preview: Preview,
    progress: UnboundedSender<Progress>,
    cancel: CancellationToken,
) -> anyhow::Result<Summary> {
    let started = Instant::now();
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
        in_flight: Default::default(),
        going: HashSet::new(),
    };
    let result = run.all(shared, &preview).await;
    let mut s = run.summary;
    s.took_ms = started.elapsed().as_millis() as u64;
    s.unticked = preview.counts().unticked;
    log_done(run.direction, run.conn.peer_name(), &s, result.is_err());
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
    /// Requests sent whose answers have not been read, oldest first.
    in_flight: std::collections::VecDeque<Awaiting>,
    /// The current folder's lines that put a file or link where the other
    /// computer has a folder, in a push. See `Awaiting::Answer::part_gone`.
    going: HashSet<String>,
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
            Direction::Push => local_project(shared, req.project)
                .await
                .context("This project is no longer on this computer.")?,
            Direction::Pull => self.take_in_project(shared, preview).await?,
        };
        let pf = shared.settings.read().await.projects_folder.clone();
        let hints = hints_for(&project, &pf, shared.home.as_deref());
        let mut both = HashMap::new();
        let carrier = preview.description_folder();
        for fp in &preview.folders {
            // Beginning a folder makes it there and records it as the project's.
            let idle = req.only_chosen && fp.chosen().next().is_none();
            if idle && carrier != Some(fp.folder) {
                both.insert(fp.folder, baseline::settled(fp, &HashSet::new()));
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
                    Side::Pull(
                        Applier::receiving(root, &shared.store, &project)?,
                        req.project,
                        fp.folder,
                    )
                }
            };
            let before = self.summary.failures.len();
            self.folder(&side, fp).await?;
            // Every answer about the folder is in by now.
            let failed = self.summary.failures[before..].iter();
            let failed = failed.map(|f| f.rel.as_str()).collect();
            both.insert(fp.folder, baseline::settled(fp, &failed));
        }
        // General permission may have been withdrawn since the preview.
        // A scoped grant alone never permits exchanging commands.
        let files_only = preview.no_commands()
            || theirs::status(self.conn)
                .await?
                .files_only(req.project, req.direction);
        if !files_only {
            swap_commands(self.conn, shared, req.project).await?;
        }
        let end = match req.direction {
            Direction::Push => Request::EndPush,
            Direction::Pull => Request::EndPull {
                project: req.project,
                files: self.summary.files,
            },
        };
        self.expect_ok(&end, "the end of the transfer").await?;
        record_transfer(
            shared,
            req.project,
            req.peer,
            req.direction,
            self.summary.files,
            StartedBy::Here(both),
        )
        .await
    }

    /// Records the pulled project here before writing, keeping existing paths
    /// and giving new folders the paths the preview showed.
    async fn take_in_project(
        &mut self,
        shared: &Shared,
        preview: &Preview,
    ) -> anyhow::Result<Project> {
        let id = preview.request.project;
        let info = match self
            .conn
            .request(&Request::ProjectInfo { project: id })
            .await?
        {
            Response::ProjectInfo(Some(i)) => i,
            other => return Err(unexpected(self.conn, "the project request", other)),
        };
        let hints: HashMap<_, _> = info
            .folders
            .iter()
            .filter_map(|f| {
                Some((
                    f.id,
                    resolve(shared.home.as_deref(), f.home_hint.as_deref()?)?,
                ))
            })
            .collect();
        let incoming = Project {
            id,
            name: info.name,
            folders: info
                .folders
                .into_iter()
                .map(|f| Folder {
                    id: f.id,
                    name: f.name,
                    local_path: None,
                })
                .collect(),
            primary: info.primary,
            commands: Vec::new(),
            last_transfer: None,
            description: match preview.request.only_chosen && !preview.description {
                true => Default::default(),
                false => info.description,
            },
        };
        let goes = |f: &&FolderPreview| !preview.request.only_chosen || f.chosen().next().is_some();
        let chosen: HashMap<_, _> = preview
            .folders
            .iter()
            .filter(goes)
            .map(|f| (f.folder, PathBuf::from(&f.dest_path)))
            .collect();
        let pf = shared.settings.read().await.projects_folder.clone();
        // Where the other computer keeps a folder places none here unseen,
        // nor one that nothing was ticked in.
        let place = !preview.unseen && !preview.request.only_chosen;
        let hints = place.then_some(&hints);
        update_projects(shared, |all| adopt(all, &incoming, &pf, &chosen, hints)).await?;
        local_project(shared, id)
            .await
            .context("The project could not be recorded.")
    }

    async fn folder(&mut self, side: &Side, fp: &FolderPreview) -> anyhow::Result<()> {
        self.here = match side {
            Side::Push(root) => root.display().to_string(),
            Side::Pull(a, ..) => a.root().display().to_string(),
        };
        self.folder = fp.name.clone();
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
                _ => self.file(side, &e.rel).await?,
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
