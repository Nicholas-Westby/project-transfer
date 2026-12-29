//! What a transfer wrote or made, by what the disk calls each entry.
//! Another spelling of a name (case, or composed against decomposed letters
//! on a Mac) can reach the same file, and removing that spelling must not
//! delete what was just written.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

/// What the disk calls a file or folder, whatever spelling reached it.
/// Looks at the entry itself and never at what a link points to, since a
/// removal takes the link away, not its target.
#[cfg(unix)]
fn identity_at(path: &Path) -> Option<(u64, u128)> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::symlink_metadata(path).ok()?;
    Some((m.dev(), u128::from(m.ino())))
}

/// Windows says it only of an open file: its volume and its ID there.
/// Its own disks fold no two names that `clashes::on_disk` keeps apart, and
/// the preview takes those for one file, but a share from a Mac also folds
/// composed against decomposed letters. The 128-bit ID, since the 64-bit
/// index can repeat on ReFS, a Dev Drive's file system; and a share that
/// keeps no IDs answers 0 for every file, which says nothing.
#[cfg(windows)]
fn identity_at(path: &Path) -> Option<(u64, u128)> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_ID_INFO, FileIdInfo,
        GetFileInformationByHandleEx,
    };
    // Backup semantics open a folder too, and the reparse flag a link and
    // not its target. Asking for no access is refused for nothing another
    // program does with the file, and takes nothing a later rename or
    // removal needs.
    let entry = std::fs::OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()?;
    let mut told = FILE_ID_INFO::default();
    // SAFETY: the handle stays open through the call, and `told` is as
    // large as the call is told it is.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            entry.as_raw_handle(),
            FileIdInfo,
            (&raw mut told).cast(),
            std::mem::size_of::<FILE_ID_INFO>() as u32,
        )
    };
    let id = u128::from_le_bytes(told.FileId.Identifier);
    (ok != 0 && id != 0).then_some((told.VolumeSerialNumber, id))
}

/// The name each entry was written by, which the disk may hold under another
/// spelling.
type Names = HashMap<(u64, u128), OsString>;

/// Shared by an `Applier` and the files it is receiving.
#[derive(Clone, Default)]
pub(super) struct Written(Arc<Mutex<Names>>);

impl Written {
    /// A lock poisoned by a panic elsewhere must not stop a removal.
    fn lock(&self) -> MutexGuard<'_, Names> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Notes what is at `path` as written, once it is in place.
    pub(super) fn note(&self, path: &Path) {
        if let (Some(id), Some(name)) = (identity_at(path), path.file_name()) {
            self.lock().insert(id, name.to_owned());
        }
    }

    /// The name this transfer wrote what is at `path` by, if it did, under
    /// any spelling.
    pub(super) fn name_of(&self, path: &Path) -> Option<OsString> {
        let id = identity_at(path)?;
        self.lock().get(&id).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Written {
        fn holds(&self, path: &Path) -> bool {
            self.name_of(path).is_some()
        }
    }

    /// One name for the same file under another spelling, where the disk
    /// has one; where it has none, the two are two files and nothing here
    /// says otherwise.
    #[test]
    fn what_was_written_is_held_under_any_name_the_disk_has_for_it() {
        let t = tempfile::tempdir().unwrap();
        let (written, other) = (t.path().join("README.md"), t.path().join("readme.md"));
        std::fs::write(&written, "x").unwrap();
        let w = Written::default();
        assert!(!w.holds(&written), "nothing is written yet");
        w.note(&written);
        assert!(w.holds(&written));
        let one_name = other.exists();
        assert_eq!(w.holds(&other), one_name);
    }

    #[test]
    fn another_file_or_folder_is_not_held() {
        let t = tempfile::tempdir().unwrap();
        let (file, folder) = (t.path().join("a.txt"), t.path().join("made"));
        std::fs::write(&file, "x").unwrap();
        std::fs::create_dir(&folder).unwrap();
        let w = Written::default();
        w.note(&file);
        w.note(&folder);
        assert!(w.holds(&file) && w.holds(&folder));
        std::fs::write(t.path().join("b.txt"), "x").unwrap();
        std::fs::create_dir(t.path().join("other")).unwrap();
        assert!(!w.holds(&t.path().join("b.txt")));
        assert!(!w.holds(&t.path().join("other")));
        assert!(!w.holds(&t.path().join("missing")));
    }

    /// A removal takes a link away and not what it points to, so a link to
    /// what was written is not what was written.
    #[cfg(unix)]
    #[test]
    fn a_link_to_what_was_written_is_not_held() {
        let t = tempfile::tempdir().unwrap();
        let file = t.path().join("a.txt");
        std::fs::write(&file, "x").unwrap();
        std::os::unix::fs::symlink("a.txt", t.path().join("link")).unwrap();
        let w = Written::default();
        w.note(&file);
        assert!(!w.holds(&t.path().join("link")));
    }
}
