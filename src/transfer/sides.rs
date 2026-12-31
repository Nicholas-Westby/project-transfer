//! One folder's two sides, and the preview made of them: what differs,
//! what the receiving computer can't hold, and what the transfer would
//! take that only that computer has.

use super::baseline::{self, Baseline};
use super::check::stamp;
use super::newer;
use super::preview::{FolderPreview, Ignored};
use super::replaced::replaced_folders;
use super::rounded;
use super::scans::{Ctx, exec_between};
use super::unholdable::drop_unholdable;
use super::{AsScanned, Bound};
use crate::manifest::{Manifest, compare, resolve_hashes};
use crate::model::{Direction, FolderId, Os};
use std::path::PathBuf;
use std::sync::Arc;
use tracing::{debug, info};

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
    /// See `newer::Read::own`.
    pub(super) own: Option<Baseline>,
}

impl Ctx<'_> {
    pub(super) async fn plan(&mut self, mut s: Sides) -> anyhow::Result<FolderPreview> {
        let bound = match self.scans.bound {
            None => Bound::No,
            Some(Direction::Push) => Bound::There,
            Some(Direction::Pull) => {
                let (found, root) = &s.dst;
                Bound::Here(Arc::new(AsScanned::of(PathBuf::from(root), found)))
            }
        };
        let ignore = self.matcher.for_pair(&mut s.src.0, &mut s.dst.0);
        exec_between(&mut s.src.0, &mut s.dst.0, [s.src_os, s.dest_os]);
        self.count_ignored(&mut s).await?;
        // The scan here noted them; the other computer keeps its own.
        let leftovers = if s.local_is_src {
            Vec::new()
        } else {
            std::mem::take(&mut s.dst.0.leftovers)
        };
        let (src, dst) = (&s.src.0, &s.dst.0);
        let mut plan = compare(src, dst);
        let mut near = Manifest::default();
        if !plan.needs_hash.is_empty() {
            let (local, remote) = self
                .hashes(s.folder, s.local_root.clone(), &plan.needs_hash)
                .await?;
            plan = if s.local_is_src {
                resolve_hashes(plan, &local, &remote)
            } else {
                resolve_hashes(plan, &remote, &local)
            };
            near = rounded::leave(&mut plan, dst);
        }
        let line = format!(
            "preview of {}: {} ({} entries) against {} ({} entries): {} changes",
            s.name,
            s.src.1,
            src.entries.len(),
            s.dst.1,
            dst.entries.len(),
            plan.changes.len()
        );
        match self.scans.pass.is_some() {
            true => debug!("{line}"),
            false => info!("{line}"),
        }
        let mut held = drop_unholdable(plan, src, dst, s.src_os, s.dest_os, &ignore);
        let mut replaced = replaced_folders(&held.plan, dst);
        replaced.extend(held.replaced);

        let usual = ignore.usual();
        let (usually, skipped) = (usual.as_ref(), &held.skipped[..]);
        let baseline = [
            baseline::expected(src, usually, skipped),
            baseline::expected_there(&near, usually, skipped),
            baseline::of_own_times(dst, |e| stamp(&e.rel, src) == stamp(&e.rel, dst)),
        ]
        .concat();
        let read = newer::Read {
            dst,
            both: s.before.as_ref(),
            own: s.own.as_ref(),
            usual: usual.as_ref(),
            dest_os: s.dest_os,
        };
        if let Some(pass) = &self.scans.pass {
            newer::apart(&mut held.plan, &read, |rel| pass.had(s.folder, rel));
        }
        let found = newer::find(&held.plan, &read);
        Ok(FolderPreview {
            folder: s.folder,
            name: s.name,
            source_path: s.src.1,
            dest_path: s.dst.1,
            dest_will_be_created: !s.dest_exists,
            // `prepare` knows whose the folder was.
            unclaimed: false,
            dest_set_up: false,
            no_exec: src.no_exec,
            plan: held.plan,
            skipped: held.skipped,
            left_in_place: held.left_in_place,
            replaced,
            leftovers,
            baseline: baseline.into(),
            unticked: found.newer.clone(),
            held: Default::default(),
            newer: found.newer,
            unproven: found.unproven.into(),
            brings_back: found.brings_back.into(),
            own_bit: found.own_bit.into(),
            bound,
            over: found.over.into(),
            renamed: held.renamed.into(),
            before: found.before.into(),
            ignored: Ignored {
                dirs: src.ignored_dirs.as_slice().into(),
                evidence: crate::ignore_rules::explain::Evidence::pair(src, dst, s.local_is_src)
                    .into(),
                files: src.ignored_in_dir.get("").copied().unwrap_or(0),
            },
        })
    }
}
