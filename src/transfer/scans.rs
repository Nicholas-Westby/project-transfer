//! What building a preview reads from both computers: folder scans and
//! the hashes of files whose times differ. A sync reads them first, so its
//! preview takes them from here instead of reading them again.

use super::baseline::{self, Baseline};
use super::newer;
use super::prepare::unexpected;
use super::preview::{FolderPreview, LeftOut, Replaced};
use super::replaced::replaced_folders;
use super::unholdable::drop_unholdable;
use super::{ignored, safe_join};
use crate::ignore_rules::{IgnoreSpec, Matcher};
use crate::manifest::{Kind, Manifest, compare, compose_for, hash_file, resolve_hashes, scan};
use crate::model::{FolderId, Os, ProjectId};
use crate::net::Connection;
use crate::protocol::{FolderScan, Request, Response};
use anyhow::Context;
use std::collections::HashMap;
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
    pub(super) remote: HashMap<FolderId, FolderScan>,
    /// By the folder here and whether its names were composed.
    pub(super) local: HashMap<(PathBuf, bool), Manifest>,
    pub(super) hashes: HashMap<FolderId, Hashes>,
}

pub(super) struct Ctx<'a> {
    pub(super) conn: &'a mut Connection,
    pub(super) spec: IgnoreSpec,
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

/// One folder's two sides: (manifest, display path) each.
pub(super) struct Sides {
    pub(super) folder: FolderId,
    pub(super) name: String,
    pub(super) src: (Manifest, String),
    pub(super) dst: (Manifest, String),
    /// This computer's side, which is hashed here.
    pub(super) local_root: PathBuf,
    pub(super) local_is_src: bool,
    pub(super) dest_exists: bool,
    pub(super) src_os: Os,
    pub(super) dest_os: Os,
    /// What both held after their last transfer, if either kept it.
    pub(super) before: Option<Baseline>,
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
        let req = Request::Manifest {
            project: self.project,
            folder: ask.folder,
            ignore: self.spec.clone(),
            folder_name: ask.folder_name.into(),
            project_name: ask.project_name.into(),
            multi_folder: ask.multi,
            from_os: Some(Os::current()),
            home_hint: ask.hint,
            name_ignored_dirs: true,
            want_baseline: self.want_baseline,
            check: self.check,
        };
        match self.conn.request(&req).await? {
            Response::Manifest(mut s) => {
                self.conn.set_peer_os(s.os);
                exec_between(&mut s.manifest, Os::current(), s.os);
                Ok(s)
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
    ) -> anyhow::Result<Manifest> {
        let compose = compose_for(other);
        if let Some(m) = self.scans.local.remove(&(root.clone(), compose)) {
            return Ok(m);
        }
        let spec = self.spec.clone();
        let shown = root.display().to_string();
        // Counts no ignored folder up front, unlike a scan for another
        // computer: a pull counts those it needs here by any name, and a
        // push never reads the counts of the copy it sends.
        let mut m =
            tokio::task::spawn_blocking(move || scan(&root, &Matcher::new(&spec)?, compose))
                .await?
                .with_context(|| format!("Could not read {shown}"))?;
        exec_between(&mut m, Os::current(), other);
        Ok(m)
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
        let local = local_hashes(local_root, paths.to_vec()).await;
        Ok((local, remote))
    }

    /// Counts the files in the destination's ignored folders that a removed
    /// or replaced folder takes along; the scans only named them.
    async fn count_ignored(&mut self, s: &mut Sides) -> anyhow::Result<()> {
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
            info!(
                "looked inside {} ignored folders of {} for a pull from {}: {} files in {:.1} s",
                asked,
                s.dst.1,
                self.conn.peer_name(),
                counts.values().sum::<u64>(),
                started.elapsed().as_secs_f64()
            );
            counts
        };
        ignored::add_counts(&mut s.dst.0, &counts);
        Ok(())
    }

    pub(super) async fn plan(&mut self, mut s: Sides) -> anyhow::Result<FolderPreview> {
        self.count_ignored(&mut s).await?;
        // The scan here noted them; the other computer keeps its own.
        let leftovers = if s.local_is_src {
            Vec::new()
        } else {
            std::mem::take(&mut s.dst.0.leftovers)
        };
        let (src, dst) = (&s.src.0, &s.dst.0);
        let mut plan = compare(src, dst);
        if !plan.needs_hash.is_empty() {
            let (local, remote) = self
                .hashes(s.folder, s.local_root.clone(), &plan.needs_hash)
                .await?;
            plan = if s.local_is_src {
                resolve_hashes(plan, &local, &remote)
            } else {
                resolve_hashes(plan, &remote, &local)
            };
        }
        info!(
            "preview of {}: {} ({} entries) against {} ({} entries): {} changes",
            s.name,
            s.src.1,
            src.entries.len(),
            s.dst.1,
            dst.entries.len(),
            plan.changes.len()
        );
        let held = drop_unholdable(plan, src, dst, s.src_os, s.dest_os);
        let mut replaced = replaced_folders(&held.plan, dst);
        replaced.extend(held.replaced);
        self.warnings.extend(replaced.iter().map(Replaced::warning));
        let usual = baseline::usual(&self.spec)?;
        let baseline = baseline::expected(src, usual.as_ref(), &held.skipped);
        let read = newer::Read {
            dst,
            both: s.before.as_ref(),
            usual: usual.as_ref(),
        };
        let found = newer::find(&held.plan, &read);
        Ok(FolderPreview {
            folder: s.folder,
            name: s.name,
            source_path: s.src.1,
            dest_path: s.dst.1,
            dest_will_be_created: !s.dest_exists,
            plan: held.plan,
            skipped: held.skipped,
            left_in_place: held.left_in_place,
            replaced,
            leftovers,
            baseline: baseline.into(),
            unticked: found.newer.clone(),
            newer: found.newer,
            before: found.before.into(),
        })
    }
}

/// Windows keeps no executable bit, so its scans say no file runs. Next to
/// one, every script on a Mac would look changed on every transfer and
/// count for Sync, so when either computer runs Windows `m` loses the bit.
fn exec_between(m: &mut Manifest, a: Os, b: Os) {
    if a == Os::Windows || b == Os::Windows {
        for e in &mut m.entries {
            if let Kind::File { exec, .. } = &mut e.kind {
                *exec = false;
            }
        }
    }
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
