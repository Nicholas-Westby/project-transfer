//! What both computers held when their last transfer ended: each file
//! they had alike, by path, size and modified time. Sync compares each
//! side with it to tell which side changed, added or removed a file. A
//! file's time can't tell that: copying or unpacking a file keeps its old
//! time, and the two computers' clocks need not agree.

use super::preview::FolderPreview;
use crate::ignore_rules::{IgnoreSpec, Matcher};
use crate::manifest::{Change, Kind, Manifest};
use crate::model::{FolderId, InstanceId, ProjectId};
use crate::net::Shared;
use std::collections::{HashMap, HashSet};
use tracing::warn;

/// One folder's files as both computers held them when their last
/// transfer ended.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Baseline(HashSet<u64>);

impl Baseline {
    /// Whether both computers held `rel` at this size and time.
    pub fn holds(&self, rel: &str, size: u64, mtime_ms: i64) -> bool {
        self.0.contains(&fingerprint(rel, size, mtime_ms))
    }
}

impl FromIterator<u64> for Baseline {
    fn from_iter<I: IntoIterator<Item = u64>>(it: I) -> Self {
        Baseline(it.into_iter().collect())
    }
}

/// A file as one number, which both computers work out alike. Changing
/// how it is made only loses what older copies of the app kept: a sync
/// then infers no removals until the next transfer.
pub fn fingerprint(rel: &str, size: u64, mtime_ms: i64) -> u64 {
    let mut h = blake3::Hasher::new();
    // The length first, so no path runs into the numbers after it.
    h.update(&(rel.len() as u64).to_le_bytes());
    h.update(rel.as_bytes());
    h.update(&size.to_le_bytes());
    h.update(&mtime_ms.to_le_bytes());
    let mut first = [0u8; 8];
    first.copy_from_slice(&h.finalize().as_bytes()[..8]);
    u64::from_le_bytes(first)
}

/// The fingerprints of the files a transfer from `src` leaves alike on
/// both computers, unless writing one fails. Not among them: the files the
/// usual ignore list leaves out, which only "Send everything" moves and a
/// sync never counts, and the names the destination can't hold.
pub(super) fn expected(
    src: &Manifest,
    spec: &IgnoreSpec,
    skipped: &[(String, String)],
) -> anyhow::Result<Vec<u64>> {
    let usual = spec
        .send_everything
        .then(|| {
            Matcher::new(&IgnoreSpec {
                send_everything: false,
                ..spec.clone()
            })
        })
        .transpose()?;
    let skipped: HashSet<&str> = skipped.iter().map(|(rel, _)| rel.as_str()).collect();
    let mut seen = HashMap::new();
    let mut usual_keeps = |rel: &str| {
        usual
            .as_ref()
            .is_none_or(|u| !u.leaves_out_with(rel, false, &mut seen))
    };
    Ok(src
        .entries
        .iter()
        .filter_map(|e| match e.kind {
            Kind::File { size, mtime_ms, .. }
                if !skipped.contains(e.rel.as_str()) && usual_keeps(&e.rel) =>
            {
                Some(fingerprint(&e.rel, size, mtime_ms))
            }
            _ => None,
        })
        .collect())
}

/// `f.baseline` without the files `failed` names, which may now differ
/// between the two computers.
pub(super) fn settled(f: &FolderPreview, failed: &HashSet<&str>) -> Vec<u64> {
    if failed.is_empty() {
        return f.baseline.to_vec();
    }
    let gone: HashSet<u64> = f
        .plan
        .changes
        .iter()
        .filter_map(|c| match c {
            Change::Add(e)
            | Change::Update { entry: e, .. }
            | Change::Replace { entry: e }
            | Change::TimestampOnly(e) => Some(e),
            Change::RemoveFile(_) | Change::RemoveDir { .. } => None,
        })
        .filter(|e| failed.contains(e.rel.as_str()))
        .filter_map(|e| match e.kind {
            Kind::File { size, mtime_ms, .. } => Some(fingerprint(&e.rel, size, mtime_ms)),
            _ => None,
        })
        .collect();
    f.baseline
        .iter()
        .copied()
        .filter(|fp| !gone.contains(fp))
        .collect()
}

/// Each folder's baseline from this computer's last transfer of `project`,
/// if this computer started it and it was with `peer`. The computer that
/// answered a transfer keeps none.
pub async fn stored(
    shared: &Shared,
    project: ProjectId,
    peer: InstanceId,
) -> Option<HashMap<FolderId, Vec<u64>>> {
    let at = {
        let projects = shared.projects.read().await;
        let t = projects
            .iter()
            .find(|p| p.id == project)?
            .last_transfer
            .as_ref()?;
        (!t.by_peer && t.peer == peer).then_some(t.at_ms)?
    };
    match shared.store.load_baselines(project) {
        // Older ones belong to transfers since replaced.
        Ok(Some(b)) if b.peer == peer && b.at_ms == at => Some(b.folders),
        Ok(_) => None,
        Err(e) => {
            // Without it, a sync infers no removals until the next transfer.
            warn!("{e:#}");
            None
        }
    }
}

#[cfg(test)]
#[path = "baseline_tests.rs"]
mod tests;
