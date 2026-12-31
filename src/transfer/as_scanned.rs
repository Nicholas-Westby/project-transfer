//! What a pass of a continuous push or pull may write over or remove: what
//! its own scan of the receiving computer's folder found, and nothing else.
//! Nobody looks a pass over, and the file whose turn comes may have been
//! saved there since that scan, or taken away. It then stays as it is, and
//! the next pass finds that it changed there. A chain's step that goes over
//! no change made there is held to its scan the same way (`Bound`).

use super::takes::nothing;
use crate::ignore_rules::is_clutter;
use crate::manifest::{Kind, Manifest, link_target, mtime_ms};
use crate::plain::fold;
use crate::recovery::Spare;
use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

/// What a pass goes by as it writes into a folder here, or takes away from
/// it.
#[derive(Clone)]
pub(crate) struct ByPass {
    pub(crate) found: Arc<AsScanned>,
    /// What the ones before it wrote.
    pub(crate) spare: Arc<Spare>,
    /// Counts the files and links that it took away, each as it goes.
    pub(crate) taken: Arc<AtomicU64>,
}

impl ByPass {
    /// The same for a transfer that no other goes before or after.
    pub(crate) fn of_one(found: Arc<AsScanned>) -> ByPass {
        ByPass {
            found,
            spare: Default::default(),
            taken: Default::default(),
        }
    }
}

/// Whether a transfer may write over nothing but what its scan of the
/// receiving computer's folder found, and which computer sees to that: the
/// one that gets the files.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Bound {
    #[default]
    No,
    /// The other one, by the scan that it made for this.
    There,
    Here(Arc<AsScanned>),
}

/// One folder as the pass's scan found it.
#[derive(Debug, PartialEq)]
pub struct AsScanned {
    root: PathBuf,
    /// Each entry by its name, whatever its case and spelling, with what it
    /// was, and once more by its name alone. As numbers, as a project can
    /// have very many of them.
    all: HashSet<u64>,
}

impl AsScanned {
    pub(crate) fn of(root: PathBuf, m: &Manifest) -> AsScanned {
        let was = m.entries.iter().map(|e| match &e.kind {
            Kind::Dir => print(&e.rel, &Was::Folder),
            Kind::File { size, mtime_ms, .. } => print(&e.rel, &Was::File(*size, *mtime_ms)),
            Kind::Symlink { target } => print(&e.rel, &Was::Link(target)),
        });
        let files = m.entries.iter().filter(|e| e.kind != Kind::Dir);
        let named = files.map(|e| print(&e.rel, &Was::Named));
        AsScanned {
            all: was.chain(named).collect(),
            root,
        }
    }

    /// Whether what is at `path`, with all that is in it, is what the scan
    /// found, or a pass's `own`. True where nothing is.
    pub(super) fn still(&self, path: &Path, own: &impl Fn(&Path) -> bool) -> io::Result<bool> {
        let meta = match std::fs::symlink_metadata(path) {
            Ok(m) => m,
            Err(e) if nothing(&e) => return Ok(true),
            Err(e) => return Err(e),
        };
        if meta.is_dir() {
            // Only what is in it can be lost.
            for item in std::fs::read_dir(path)? {
                let item = item?;
                let clutter = is_clutter(&item.file_name().to_string_lossy());
                if !clutter && !self.still(&item.path(), own)? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        // Nothing is lost with a pipe or a socket, which no scan lists.
        if !(meta.is_file() || meta.is_symlink()) {
            return Ok(true);
        }
        let was = if meta.is_symlink() {
            self.has(path, &Was::Link(&link_target(path)?))
        } else {
            self.has(path, &Was::File(meta.len(), mtime_ms(&meta)))
        };
        Ok(was || own(path))
    }

    /// Whether the scan found a file or link of just this name.
    pub(super) fn had(&self, path: &Path) -> bool {
        self.has(path, &Was::Named)
    }

    fn has(&self, path: &Path, was: &Was) -> bool {
        let Ok(rel) = path.strip_prefix(&self.root) else {
            return false;
        };
        let rel = rel.to_string_lossy();
        let rel = rel.replace(std::path::MAIN_SEPARATOR, "/");
        self.all.contains(&print(&rel, was))
    }
}

/// What an entry was, or is now.
enum Was<'a> {
    Folder,
    File(u64, i64),
    Link(&'a str),
    /// A file or link, whatever is in it. A name that only got another case
    /// is another one here, or a disk that has both would seem to have lost
    /// the one that is about to come.
    Named,
}

fn print(rel: &str, was: &Was) -> u64 {
    let mut h = blake3::Hasher::new_derive_key("Project Transfer pass: an entry as it was scanned");
    let name = match was {
        Was::Named => rel.into(),
        _ => fold(rel),
    };
    // The length first, so that no name runs into what follows it.
    h.update(&(name.len() as u64).to_le_bytes());
    h.update(name.as_bytes());
    match was {
        Was::Folder => h.update(&[0]),
        Was::File(size, at) => {
            h.update(&[1]);
            h.update(&size.to_le_bytes());
            h.update(&at.to_le_bytes())
        }
        Was::Link(target) => {
            h.update(&[2]);
            h.update(target.as_bytes())
        }
        Was::Named => h.update(&[3]),
    };
    let mut first = [0u8; 8];
    first.copy_from_slice(&h.finalize().as_bytes()[..8]);
    u64::from_le_bytes(first)
}

#[cfg(test)]
#[path = "as_scanned_tests.rs"]
pub(super) mod tests;
