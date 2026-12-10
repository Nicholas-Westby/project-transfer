//! What both computers held when their last transfer ended: each file
//! they had alike, by path, size and modified time, and each link by
//! path and target. Sync compares each side's files with it to tell
//! which side changed, added or removed one. A file's time can't tell
//! that: copying or unpacking a file keeps its old time, and the two
//! computers' clocks need not agree.

use super::preview::{FolderPreview, under_any};
use crate::ignore_rules::{IgnoreSpec, Matcher};
use crate::manifest::{Change, Kind, Manifest};
use crate::model::{FolderId, InstanceId, Project, ProjectId};
use crate::net::Shared;
use crate::protocol::FolderScan;
use std::collections::{HashMap, HashSet};
use tracing::warn;

/// One folder's files as both computers held them when their last
/// transfer ended.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Baseline(HashSet<u64>);

impl Baseline {
    /// Whether both computers held `rel` at this size and time.
    pub fn holds(&self, rel: &str, size: u64, mtime_ms: i64) -> bool {
        self.fingerprint_of(rel, size, mtime_ms).is_some()
    }

    /// The file's fingerprint, if both computers held it.
    pub fn fingerprint_of(&self, rel: &str, size: u64, mtime_ms: i64) -> Option<u64> {
        let fp = fingerprint(rel, size, mtime_ms);
        self.0.contains(&fp).then_some(fp)
    }

    /// The link's fingerprint, if both computers held it with this
    /// target. A record from a version that kept no links holds none,
    /// so a missing one doesn't say that the link changed.
    pub fn link_fingerprint_of(&self, rel: &str, target: &str) -> Option<u64> {
        let fp = link_fingerprint(rel, target);
        self.0.contains(&fp).then_some(fp)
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

/// A link as one number, from its path and where it points. Made under
/// a key of its own, so that it is never a file's: a version that keeps
/// no links looks up files only, and reads past these.
pub fn link_fingerprint(rel: &str, target: &str) -> u64 {
    let mut h = blake3::Hasher::new_derive_key("Project Transfer baseline: a link");
    h.update(&(rel.len() as u64).to_le_bytes());
    h.update(rel.as_bytes());
    h.update(target.as_bytes());
    let mut first = [0u8; 8];
    first.copy_from_slice(&h.finalize().as_bytes()[..8]);
    u64::from_le_bytes(first)
}

/// With "Send everything", the usual ignore list: what it leaves out never
/// travels otherwise, so no baseline holds it.
pub(super) fn usual(spec: &IgnoreSpec) -> anyhow::Result<Option<Matcher>> {
    spec.send_everything
        .then(|| {
            Matcher::new(&IgnoreSpec {
                send_everything: false,
                ..spec.clone()
            })
        })
        .transpose()
}

/// The fingerprints of the files and links a transfer from `src` leaves
/// alike on both computers, unless writing one fails. Not among them:
/// what `usual` leaves out, which only "Send everything" moves and a sync
/// never counts, and the names the destination can't hold.
pub(super) fn expected(
    src: &Manifest,
    usual: Option<&Matcher>,
    skipped: &[(String, String)],
) -> Vec<u64> {
    let skipped: HashSet<&str> = skipped.iter().map(|(rel, _)| rel.as_str()).collect();
    let mut seen = HashMap::new();
    let mut usual_keeps =
        |rel: &str| usual.is_none_or(|u| !u.leaves_out_with(rel, false, &mut seen));
    let mut arrives = |rel: &str| !skipped.contains(rel) && usual_keeps(rel);
    src.entries
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::File { size, mtime_ms, .. } if arrives(&e.rel) => {
                Some(fingerprint(&e.rel, *size, *mtime_ms))
            }
            Kind::Symlink { target } if arrives(&e.rel) => Some(link_fingerprint(&e.rel, target)),
            _ => None,
        })
        .collect()
}

/// `f.baseline` as the transfer leaves it. The files and links of a change
/// that was unticked or `failed` may now differ between the two computers:
/// each loses its new fingerprint and keeps what both held before, if
/// anything, so the next transfer still sees which side changed it.
pub(super) fn settled(f: &FolderPreview, failed: &HashSet<&str>) -> Vec<u64> {
    if failed.is_empty() && f.unticked.is_empty() {
        return f.baseline.to_vec();
    }
    let left = |rel: &str| f.is_unticked(rel) || under_any(rel, |p| failed.contains(p));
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
        .filter(|e| left(&e.rel))
        .filter_map(|e| match &e.kind {
            Kind::File { size, mtime_ms, .. } => Some(fingerprint(&e.rel, *size, *mtime_ms)),
            Kind::Symlink { target } => Some(link_fingerprint(&e.rel, target)),
            Kind::Dir => None,
        })
        .collect();
    let kept = f.before.iter().filter(|(rel, _)| left(rel));
    f.baseline
        .iter()
        .copied()
        .filter(|fp| !gone.contains(fp))
        .chain(kept.map(|(_, fp)| *fp))
        .collect()
}

/// Which computer keeps what both held when their last transfer ended.
pub(super) enum KeptBy {
    /// This one, which started it: each folder's baseline.
    Here(HashMap<FolderId, Vec<u64>>),
    /// The other one, which sends it with each folder's scan.
    There,
    /// Neither, or the project moved with another computer since.
    Nobody,
}

impl KeptBy {
    /// Who keeps the record of the last transfer of `local` with `peer`,
    /// as long as neither moved the project with another computer since:
    /// `with_you` is the other computer's word on that. The computer that
    /// started the transfer keeps it.
    pub(super) async fn find(
        shared: &Shared,
        local: Option<&Project>,
        peer: InstanceId,
        with_you: bool,
    ) -> KeptBy {
        let last = local
            .and_then(|p| Some((p.id, p.last_transfer.as_ref()?)))
            .filter(|(_, t)| t.peer == peer && with_you);
        match last {
            Some((id, t)) if !t.by_peer => {
                KeptBy::Here(stored(shared, id, peer).await.unwrap_or_default())
            }
            Some(_) => KeptBy::There,
            None => KeptBy::Nobody,
        }
    }

    /// One folder's record, given its scan on the other computer.
    pub(super) fn folder(&self, id: FolderId, scan: &FolderScan) -> Option<Baseline> {
        match self {
            KeptBy::Here(folders) => folders.get(&id).map(|b| b.iter().copied().collect()),
            KeptBy::There => scan.baseline.as_ref().map(|b| b.iter().copied().collect()),
            KeptBy::Nobody => None,
        }
    }

    /// This computer's own record of its last transfer of `local` with
    /// `peer`, if it started that one, where the two share no record any
    /// more: the other computer moved the project with another since.
    /// What that computer has now may differ, but a file here that is
    /// still as this record has it is one it had too (`newer::Read::own`).
    pub(super) async fn own(
        &self,
        shared: &Shared,
        local: Option<&Project>,
        peer: InstanceId,
    ) -> HashMap<FolderId, Vec<u64>> {
        match (self, local) {
            (KeptBy::Nobody, Some(p)) => stored(shared, p.id, peer).await.unwrap_or_default(),
            _ => HashMap::new(),
        }
    }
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
