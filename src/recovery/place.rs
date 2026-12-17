//! Whether a folder is the store, is inside it or holds it. The disk
//! answers as far as the folder exists: it follows links and gives each
//! name as it holds it, so a path through a link or a short name doesn't
//! pass for another folder. What isn't there yet has no spelling on disk,
//! so names are compared without regard to case besides, as most disks on
//! Windows and macOS take them.

use super::History;
use std::ffi::OsStr;
use std::io;
use std::path::{Component, Path, PathBuf};

impl History {
    /// A project containing the store would send old versions to the peer,
    /// and deleting it could recursively save the store itself.
    pub(crate) fn check_root(&self, root: &Path) -> io::Result<()> {
        let root = on_disk(root)?;
        let overlaps = |store: &PathBuf| within(store, &root) || within(&root, store);
        if self.places()?.iter().any(overlaps) {
            return Err(io::Error::other(
                "This folder overlaps Project Transfer's recovery history. Choose another folder.",
            ));
        }
        Ok(())
    }

    /// Whether `folder` is the store or inside it.
    pub(super) fn holds(&self, folder: &Path) -> io::Result<bool> {
        let folder = on_disk(folder)?;
        Ok(self.places()?.iter().any(|store| within(&folder, store)))
    }

    /// Where the store is: under the data home by its name, and where the
    /// disk has it, should a link lead elsewhere.
    fn places(&self) -> io::Result<Vec<PathBuf>> {
        let home = self.dir.parent().expect("recovery is under the data home");
        let named = home.canonicalize()?.join("recovery");
        let real = on_disk(&self.dir)?;
        Ok(if real == named {
            vec![named]
        } else {
            vec![named, real]
        })
    }
}

/// `path` as the disk has it, as far as it exists, and the rest as given.
fn on_disk(path: &Path) -> io::Result<PathBuf> {
    let path = std::path::absolute(path)?;
    for head in path.ancestors() {
        let Ok(mut found) = head.canonicalize() else {
            continue;
        };
        let rest = path.strip_prefix(head).map_err(io::Error::other)?;
        for part in rest.components() {
            match part {
                Component::Normal(name) => found.push(name),
                // Below a folder that isn't there, ".." only leads back up.
                Component::ParentDir => {
                    found.pop();
                }
                _ => {}
            }
        }
        return Ok(found);
    }
    // Not even its drive is there, so nothing can be written to it.
    Ok(path)
}

/// Whether `inner` is `outer` or below it.
fn within(inner: &Path, outer: &Path) -> bool {
    let mut names = inner.components();
    outer.components().all(|o| {
        names
            .next()
            .is_some_and(|i| same(i.as_os_str(), o.as_os_str()))
    })
}

fn same(a: &OsStr, b: &OsStr) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}
