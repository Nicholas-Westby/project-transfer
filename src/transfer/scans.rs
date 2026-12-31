//! What building a preview reads from both computers: folder scans and
//! the hashes of files whose times differ. A sync reads them first, so its
//! preview takes them from here instead of reading them again. What one
//! folder's preview is made of them is in `sides.rs`.

use super::prepare::unexpected;
use super::preview::LeftOut;
use super::sides::Sides;
use super::{ignored, safe_join};
use crate::ignore_rules::{Active, IgnoreSpec, Matcher};
use crate::manifest::{Entry, Kind, Manifest, Reads, compose_for, hash_file, scan_with};
use crate::model::{Direction, FolderId, Os, ProjectId};
use crate::net::Connection;
use crate::protocol::{FolderScan, Request, Response};
use anyhow::Context;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;
use tracing::info;

/// One folder's hashes of the files whose sizes match but whose times
/// differ, by path: (this computer's, the other computer's).
pub(super) type Hashes = (HashMap<String, String>, HashMap<String, String>);

/// Scans and hashes already read over this connection, each used once in
/// place of reading it again.
#[derive(Default)]
pub(super) struct Scans {
    /// The rule indices in the scans refer to this exact list, even if
    /// someone edits Settings during an unattended comparison.
    pub(super) rules: Option<(IgnoreSpec, Matcher)>,
    pub(super) remote: HashMap<FolderId, FolderScan>,
    /// By the folder here and whether its names were composed.
    pub(super) local: HashMap<(PathBuf, bool), Manifest>,
    pub(super) hashes: HashMap<FolderId, Hashes>,
    /// For a pass of a continuous push or pull, which nobody is asked to
    /// approve: its own record of what both computers held.
    pub(super) pass: Option<super::continuous::Record>,
    /// The transfer goes this way and writes over nothing but what these
    /// find: see `FolderPreview::bound`.
    pub(super) bound: Option<Direction>,
}

pub(super) struct Ctx<'a> {
    pub(super) conn: &'a mut Connection,
    pub(super) spec: IgnoreSpec,
    pub(super) matcher: Matcher,
    pub(super) history: &'a crate::recovery::History,
    pub(super) project: ProjectId,
    pub(super) warnings: Vec<String>,
    pub(super) left_out: Vec<LeftOut>,
    pub(super) scans: Scans,
    /// Each folder scan asks for the other computer's baseline, for a sync.
    pub(super) want_baseline: bool,
    /// The scans are for a check for changes, not a preview.
    pub(super) check: bool,
}

/// What the other computer needs to scan a folder, or to say where it
/// would land there.
pub(super) struct Ask<'a> {
    pub(super) folder: FolderId,
    pub(super) folder_name: &'a str,
    pub(super) project_name: &'a str,
    pub(super) multi: bool,
    pub(super) hint: Option<String>,
}

impl Ctx<'_> {
    pub(super) fn leave_out(&mut self, name: &str, reason: String) {
        self.left_out.push(LeftOut {
            name: name.to_string(),
            reason,
        });
    }

    pub(super) async fn remote_scan(&mut self, ask: Ask<'_>) -> anyhow::Result<FolderScan> {
        if let Some(scan) = self.scans.remote.remove(&ask.folder) {
            return Ok(scan);
        }
        let pass = self.scans.pass.as_ref();
        // Kept for a pull, it would pass there for the look of a continuous
        // pull, whose files are counted.
        let bound = self.scans.bound == Some(Direction::Push);
        let req = Request::Manifest {
            project: self.project,
            folder: ask.folder,
            ignore: self.spec.clone().spelled_out(),
            folder_name: ask.folder_name.into(),
            project_name: ask.project_name.into(),
            multi_folder: ask.multi,
            from_os: Some(Os::current()),
            home_hint: ask.hint,
            name_ignored_dirs: true,
            want_baseline: self.want_baseline,
            check: self.check,
            pass: pass.and_then(|p| p.id),
            quick: pass.is_some_and(|p| p.reads == Reads::Lists),
            bound,
        };
        match self.conn.request(&req).await? {
            Response::Manifest(s) => {
                // Older peers silently skip unknown fields. Never compare
                // a filtered copy with one that missed its conditions.
                if self.matcher.has_conditions() && s.exists && s.manifest.conditions.is_none() {
                    return Err(crate::net::on_peer(format!(
                        "Update Project Transfer on {} to use conditional ignores, then try again.",
                        self.conn.peer_name()
                    )));
                }
                // The copy here, scanned next, has to be read the same way.
                let by_look = s.manifest.by_look || !s.exists;
                if self.matcher.by_look != by_look {
                    let mut spec = self.spec.clone().spelled_out();
                    spec.by_look = by_look;
                    self.matcher = Matcher::new(&spec)?;
                }
                self.conn.set_peer_os(s.os);
                Ok(*s)
            }
            other => Err(unexpected(self.conn, "the folder scan", other)),
        }
    }

    /// This computer's copy of a folder, to compare with the other
    /// computer's, which runs `other`.
    pub(super) async fn local_scan(
        &mut self,
        root: PathBuf,
        other: Os,
        conditions: Option<&Active>,
    ) -> anyhow::Result<Manifest> {
        let compose = compose_for(other);
        if let Some(m) = self.scans.local.remove(&(root.clone(), compose)) {
            return Ok(m);
        }
        self.history.check_root(&root)?;
        let matcher = self.matcher.clone();
        let known = conditions.cloned();
        let shown = root.display().to_string();
        let reads = self.scans.pass.as_ref().map(|p| p.reads);
        let reads = reads.unwrap_or_default();
        // Counts no ignored folder up front, unlike a scan for another
        // computer: a pull counts those it needs here by any name, and a
        // push never reads the counts of the copy it sends.
        let scan = move || scan_with(&root, &matcher, compose, known, reads);
        tokio::task::spawn_blocking(scan)
            .await?
            .with_context(|| format!("Could not read {shown}"))
    }

    async fn remote_hashes(
        &mut self,
        folder: FolderId,
        paths: &[String],
    ) -> anyhow::Result<HashMap<String, String>> {
        let req = Request::Hashes {
            project: self.project,
            folder,
            paths: paths.to_vec(),
        };
        match self.conn.request(&req).await? {
            Response::Hashes(h) => Ok(h),
            other => Err(unexpected(self.conn, "the hash request", other)),
        }
    }

    /// Both computers' hashes of `paths` in one folder, whose copy here is
    /// at `local_root`.
    pub(super) async fn hashes(
        &mut self,
        folder: FolderId,
        local_root: PathBuf,
        paths: &[String],
    ) -> anyhow::Result<Hashes> {
        if let Some(h) = self.scans.hashes.remove(&folder) {
            return Ok(h);
        }
        let remote = self.remote_hashes(folder, paths).await?;
        if remote.is_empty() {
            return Ok(Hashes::default());
        }
        let local = local_hashes(local_root, paths.to_vec()).await;
        Ok((local, remote))
    }

    /// Counts the files in the destination's ignored folders that a removed
    /// or replaced folder takes along; the scans only named them.
    pub(super) async fn count_ignored(&mut self, s: &mut Sides) -> anyhow::Result<()> {
        let dirs = ignored::needed(&s.src.0, &s.dst.0);
        if dirs.is_empty() {
            return Ok(());
        }
        let counts = if s.local_is_src {
            let req = Request::CountFiles {
                project: self.project,
                folder: s.folder,
                dirs,
            };
            match self.conn.request(&req).await? {
                Response::FileCounts(c) => c,
                other => return Err(unexpected(self.conn, "the file count", other)),
            }
        } else {
            let (root, asked, started) = (s.local_root.clone(), dirs.len(), Instant::now());
            let counted = tokio::task::spawn_blocking(move || ignored::count_own(&root, &dirs));
            let counts = counted
                .await?
                .map_err(|e| anyhow::anyhow!(ignored::count_failed(&e, "this computer")))?;
            if self.scans.pass.is_none() {
                info!(
                    "looked inside {} ignored folders of {} for a pull from {}: {} files in {:.1} s",
                    asked,
                    s.dst.1,
                    self.conn.peer_name(),
                    counts.values().sum::<u64>(),
                    started.elapsed().as_secs_f64()
                );
            }
            counts
        };
        ignored::add_counts(&mut s.dst.0, &counts);
        Ok(())
    }
}

/// Windows keeps no executable bit, so its scans say no file runs. Next to
/// one, every script on a Mac would look changed on every transfer and
/// count for Sync, so when either computer runs Windows both copies lose
/// the bit. A copy on a disk that keeps none (`Manifest::no_exec`) takes
/// the other one's, with which its files are sent then.
pub(super) fn exec_between(a: &mut Manifest, b: &mut Manifest, os: [Os; 2]) {
    fn give(m: &mut Manifest, runs: impl Fn(&str) -> bool) {
        for e in &mut m.entries {
            if let Kind::File { exec, .. } = &mut e.kind {
                *exec = runs(&e.rel);
            }
        }
    }
    if os.contains(&Os::Windows) {
        give(a, |_| false);
        give(b, |_| false);
        return;
    }
    let (from, to) = match (a.no_exec, b.no_exec) {
        (true, false) => (b, a),
        (false, true) => (a, b),
        // Neither says of any file that it runs, or both do as it is.
        _ => return,
    };
    let runs = |e: &&Entry| matches!(e.kind, Kind::File { exec: true, .. });
    let all: HashSet<&str> = from.entries.iter().filter(runs).map(|e| &*e.rel).collect();
    give(to, |rel| all.contains(rel));
}

async fn local_hashes(root: PathBuf, paths: Vec<String>) -> HashMap<String, String> {
    tokio::task::spawn_blocking(move || {
        paths
            .into_iter()
            .filter_map(|rel| {
                let p = safe_join(&root, &rel).ok()?;
                std::fs::symlink_metadata(&p)
                    .ok()?
                    .is_file()
                    .then_some(())?;
                Some((rel, hash_file(&p).ok()?))
            })
            .collect()
    })
    .await
    .unwrap_or_default()
}

#[cfg(test)]
#[path = "scans_tests.rs"]
mod tests;
