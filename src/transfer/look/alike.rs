//! What a look makes of one folder's two copies: which of their files hold
//! the same, and what one of them has alone.

use super::super::changed::Paths;
use super::super::look_folders::Both;
use super::super::scans::{Ctx, Hashes};
use super::super::sync_count::{Tally, tally_folder};
use super::Look;
use crate::ignore_rules::Matcher;
use crate::manifest::{Kind, Manifest, Plan, compare};
use crate::model::{FolderId, Os};
use std::collections::{HashMap, HashSet};
use std::path::Path;

impl Look<'_> {
    /// The files that both copies of the folder `id` hold alike although
    /// their times differ, and whether the copies differ in more than that.
    /// `root` is where this computer has it.
    pub(super) async fn alike(
        &mut self,
        ctx: &mut Ctx<'_>,
        (id, root): (FolderId, &Path),
        mine: &Manifest,
        theirs: &Manifest,
    ) -> anyhow::Result<(HashSet<String>, bool)> {
        let mut same = HashSet::new();
        let Plan {
            changes,
            needs_hash: needs,
        } = compare(mine, theirs);
        let ask = match self.known.as_deref() {
            Some(k) => {
                let (known_same, ask) = k.recall(id, &needs, mine, theirs);
                same = known_same;
                ask
            }
            None => needs.clone(),
        };
        let mut hashes = Hashes::default();
        if !ask.is_empty() {
            hashes = ctx.hashes(id, root.to_owned(), &ask).await?;
            let (local, remote_hashes) = &hashes;
            let matched = |r: &&String| {
                local
                    .get(*r)
                    .is_some_and(|h| remote_hashes.get(*r) == Some(h))
            };
            same.extend(ask.iter().filter(matched).cloned());
        }
        if let Some(k) = self.known.as_deref_mut() {
            k.keep(id, &needs, &hashes, mine, theirs);
        }
        if !needs.is_empty() {
            // For a preview made of this look, which would take what
            // isn't in here for files that differ.
            for rel in &same {
                hashes.0.entry(rel.clone()).or_default();
                hashes.1.entry(rel.clone()).or_default();
            }
            ctx.scans.hashes.insert(id, hashes);
        }
        let differ = changes.iter().any(|c| !same.contains(c.rel()));
        Ok((same, differ))
    }
}

/// A check's count of a folder the other computer's project lacks: every
/// file here. Only a preview needs where it would go there, and finding
/// that out scans the place there, which may be a big folder.
pub(super) async fn only_here(
    ctx: &mut Ctx<'_>,
    f: &Both,
    tally: &mut Tally,
    paths: Option<&mut Paths>,
) -> anyhow::Result<bool> {
    if let Some(root) = &f.here {
        // Known once a folder of the project has been scanned there.
        let os = ctx.conn.peer_os().unwrap_or(Os::current());
        let mine = ctx.local_scan(root.clone(), os, None).await?;
        tally_folder(
            tally,
            Some(&mine),
            None,
            &HashSet::new(),
            None,
            (Os::current(), os),
            paths,
        );
    }
    Ok(false)
}

/// `m` without what `usual` leaves out.
pub(super) fn kept(m: &Manifest, usual: &Matcher) -> Manifest {
    let mut seen = HashMap::new();
    Manifest {
        entries: m
            .entries
            .iter()
            .filter(|e| !usual.leaves_out_with(&e.rel, e.kind == Kind::Dir, &mut seen))
            .cloned()
            .collect(),
        ..Default::default()
    }
}
