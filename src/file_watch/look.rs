//! A look at the watched folders, as a scan for a transfer reads them.

use super::Place;
use crate::manifest::{Kind, Manifest, Reads, scan_with};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub(super) struct Found {
    /// With the rules read by what is in each folder.
    pub(super) places: Vec<Place>,
    /// Every folder in them that isn't left out.
    pub(super) folders: Vec<PathBuf>,
    /// Another one after anything changed.
    pub(super) digest: Option<u64>,
    /// As `Manifest` has it.
    pub(super) behind: bool,
    pub(super) reads: Reads,
    pub(super) took: Duration,
}

pub(super) fn look(places: Vec<Place>, reads: Reads) -> Found {
    let started = Instant::now();
    let mut hash = Some(blake3::Hasher::new());
    let mut folders = Vec::new();
    let mut behind = false;
    let places = places.into_iter().map(|mut p| {
        match scan_with(&p.root, &p.rules, false, None, reads) {
            Ok(mut m) => {
                behind |= m.behind;
                if p.rules.has_conditions() {
                    p.rules = p.rules.for_pair(&mut m, &mut Manifest::default());
                }
                if let Some(h) = &mut hash {
                    note(h, &m);
                }
                let dirs = m.entries.iter().filter(|e| e.kind == Kind::Dir);
                folders.extend(dirs.map(|e| p.root.join(&e.rel)));
            }
            // A file that came or went meanwhile can end a scan. The next
            // one says how the folder is.
            Err(e) => {
                tracing::debug!("could not look at {}: {e:#}", p.root.display());
                hash = None;
            }
        }
        p
    });
    let places = places.collect();
    let digest = hash.map(|h| {
        let mut first = [0u8; 8];
        first.copy_from_slice(&h.finalize().as_bytes()[..8]);
        u64::from_le_bytes(first)
    });
    Found {
        places,
        folders,
        digest,
        behind,
        reads,
        took: started.elapsed(),
    }
}

fn note(h: &mut blake3::Hasher, m: &Manifest) {
    for e in &m.entries {
        h.update(&(e.rel.len() as u64).to_le_bytes());
        h.update(e.rel.as_bytes());
        match &e.kind {
            Kind::Dir => h.update(&[0]),
            Kind::File { size, mtime_ms, .. } => {
                h.update(&[1]);
                h.update(&size.to_le_bytes());
                h.update(&mtime_ms.to_le_bytes())
            }
            Kind::Symlink { target } => {
                h.update(&[2]);
                h.update(target.as_bytes())
            }
        };
    }
}
