//! Taking away a file or a link, never what a link leads to.

use std::io;
use std::path::Path;

/// Whether `path` is a link that this system keeps as a folder. Windows
/// does so with a link to a folder, a junction among them; no other system
/// has such a thing.
pub(super) fn folder_link(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileTypeExt;
        std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink_dir())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}

/// Windows refuses to delete a read-only file, rename over one or open one
/// for writing (which setting its time does), and Git makes its object files
/// read-only; the mirror must change them like any other. It keeps a folder
/// that is marked so too, as one with an icon of its own is. Elsewhere the
/// file's own mode stops none of these.
#[cfg(windows)]
pub(super) fn make_writable(path: &Path) {
    if let Ok(m) = std::fs::symlink_metadata(path)
        && !m.is_symlink()
        && m.permissions().readonly()
    {
        let mut p = m.permissions();
        // Only the Windows read-only attribute changes; there is no unix mode here.
        #[allow(clippy::permissions_set_readonly_false)]
        p.set_readonly(false);
        let _ = std::fs::set_permissions(path, p);
    }
}

#[cfg(not(windows))]
pub(super) fn make_writable(_path: &Path) {}

/// Removes the file or link at `path`. A link that Windows keeps as a
/// folder is refused as a file ("Access is denied") and goes as a folder,
/// which takes the link alone: what it leads to stays as it is.
pub(super) fn unlink(path: &Path) -> io::Result<()> {
    if folder_link(path) {
        std::fs::remove_dir(path)
    } else {
        std::fs::remove_file(path)
    }
}

#[cfg(test)]
#[path = "unlink_tests.rs"]
pub(super) mod tests;
