//! A read-only comparison for peers without permission to see a manifest.
//! No remote path, pattern or folder hint selects what a computer reads.
//! The caller supplies one digest for the whole project and tie breakers.
//! Only a direction (or no difference) goes back to it.
use super::baseline::Baseline;
use super::sync_count::{SyncChoice, Tally};
use crate::ignore_rules::{IgnoreSpec, Matcher};
use crate::manifest::{self, Kind};
use crate::model::{Baselines, Direction, InstanceId, Os, Project};
use crate::net::Shared;
use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Summary {
    digest: [u8; 32],
    files: u64,
    newest: Option<i64>,
    changes: Option<u64>,
    last: Option<i64>,
    description: i64,
}

// A fresh scan can involve reading every file. Keep concurrent scans bounded,
// even when a connection goes away before its blocking work returns.
static SCANS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

pub(crate) async fn summarize(
    shared: &Shared,
    project: &Project,
    peer: InstanceId,
    os: Os,
) -> anyhow::Result<Summary> {
    let spec = IgnoreSpec::for_project(&*shared.settings.read().await, project.id);
    let p = project.clone();
    let store = shared.store.clone();
    let cancel = CancellationToken::new();
    let _guard = cancel.clone().drop_guard();
    let slot = SCANS.acquire().await?;
    tokio::task::spawn_blocking(move || {
        let _slot = slot;
        let last = p.last_transfer.as_ref().filter(|r| r.peer == peer);
        let baseline = last.filter(|t| !t.by_peer).and_then(|t| {
            store
                .load_baselines(p.id)
                .ok()
                .flatten()
                .filter(|b| b.peer == peer && b.at_ms == t.at_ms)
        });
        for root in p.folders.iter().filter_map(|f| f.local_path.as_ref()) {
            store.recovery.check_root(root)?;
        }
        let matcher = Matcher::new(&spec)?;
        let mut summary = scan(&p, os, &matcher, baseline.as_ref(), &cancel)?;
        summary.last = last.map(|t| t.at_ms);
        Ok(summary)
    })
    .await?
}

fn scan(
    p: &Project,
    peer: Os,
    matcher: &Matcher,
    baseline: Option<&Baselines>,
    cancel: &CancellationToken,
) -> anyhow::Result<Summary> {
    let windows = cfg!(windows) || peer == Os::Windows;
    let mut hash = blake3::Hasher::new();
    let mut files = 0;
    let mut newest = None;
    let mut changes = 0;
    let mut folders: Vec<_> = p
        .folders
        .iter()
        .map(|f| (crate::plain::name(&f.name).to_lowercase(), f))
        .collect();
    folders.sort_by(|a, b| a.0.cmp(&b.0));
    serde_json::to_writer(&mut hash, &p.description.text)?;
    for (name, f) in folders {
        ensure!(!cancel.is_cancelled(), "Status check cancelled.");
        let root = f
            .local_path
            .as_deref()
            .context("A folder has no location.")?;
        ensure!(root.is_dir(), "A project folder is unavailable.");
        let m = manifest::scan(root, matcher, manifest::compose_for(peer))?;
        serde_json::to_writer(&mut hash, &("folder", name))?;
        let recorded = baseline
            .and_then(|b| b.folders.get(&f.id))
            .map_or(&[][..], Vec::as_slice);
        let before: Baseline = recorded.iter().copied().collect();
        let (mut same, mut fresh) = (0u64, 0u64);
        for e in m.entries {
            ensure!(!cancel.is_cancelled(), "Status check cancelled.");
            let rel = &e.rel;
            if windows && !super::unholdable::windows_holds(rel) {
                continue;
            }
            match e.kind {
                Kind::File {
                    size,
                    mtime_ms,
                    exec,
                } => {
                    let file = super::safe_join(root, rel)?;
                    ensure!(
                        file.symlink_metadata()?.is_file(),
                        "A file changed during the scan."
                    );
                    let digest = manifest::hash_file(&file)?;
                    serde_json::to_writer(&mut hash, &("file", rel, exec && !windows, digest))?;
                    files += 1;
                    newest = newest.max(Some(mtime_ms));
                    if before.holds(rel, size, mtime_ms) {
                        same += 1;
                    } else {
                        fresh += 1;
                    }
                }
                Kind::Dir => serde_json::to_writer(&mut hash, &("dir", rel))?,
                Kind::Symlink { target } if !windows => {
                    serde_json::to_writer(&mut hash, &("link", rel, &target))?;
                    files += 1;
                    if before.link_fingerprint_of(rel, &target).is_some() {
                        same += 1;
                    } else {
                        fresh += 1;
                    }
                }
                Kind::Symlink { .. } => {}
            }
        }
        // An edited file is new as it is and gone as it was, and the record
        // holds no paths to pair the two by. Counted once, as a sync counts
        // it: both would let one edit outvote whatever the other side did.
        let gone = (recorded.len() as u64).saturating_sub(same);
        changes += fresh.max(gone);
    }
    Ok(Summary {
        digest: *hash.finalize().as_bytes(),
        files,
        newest,
        changes: baseline.map(|_| changes),
        last: None,
        description: p.description.at_ms,
    })
}

/// The direction is an estimate. Only the side that started a previous
/// transfer has its baseline. No per-path information crosses the connection
/// to resolve conflicting edits. Use Sync's usual tie breaker.
pub(crate) fn direction(caller: Option<&Summary>, host: &Summary) -> Option<Direction> {
    let Some(here) = caller else {
        return Some(Direction::Pull);
    };
    if here.digest == host.digest {
        return None;
    }
    let (mut a, mut b) = (here.files, host.files);
    if here.last.is_some() && host.last.is_some() {
        let recent = |s: &Summary| u64::from(s.newest > s.last || Some(s.description) > s.last);
        match (here.changes, host.changes) {
            (Some(0), None) if recent(here) == 0 => return Some(Direction::Pull),
            (None, Some(0)) if recent(host) == 0 => return Some(Direction::Push),
            (Some(n), None) => (a, b) = (n.max(recent(here)), recent(host)),
            (None, Some(n)) => (a, b) = (recent(here), n.max(recent(host))),
            _ => {}
        }
    }
    let latest = |s: &Summary| s.newest.max((s.description > 0).then_some(s.description));
    Some(
        SyncChoice::from_tally(Tally {
            here: a,
            there: b,
            newest_here: latest(here),
            newest_there: latest(host),
            ..Tally::default()
        })
        .direction,
    )
}

#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
