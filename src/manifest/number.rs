//! Which folder a path leads to just now. A program or a person can put
//! another one in the place of a project's folder.

use std::io;
use std::path::Path;

/// The disk's own number and the folder's there. No other folder has it while
/// this one exists: a disk can give a new one the number of one that was
/// removed.
pub type Number = (u64, u64);

/// The number of the folder that `path` leads to. None on a disk that has
/// none for its folders. Fails where there is no folder.
#[cfg(unix)]
pub(crate) fn number(path: &Path) -> io::Result<Option<Number>> {
    use std::os::unix::fs::MetadataExt as _;
    let m = std::fs::metadata(path)?;
    Ok(Some((m.dev(), m.ino())))
}

#[cfg(windows)]
pub(crate) fn number(path: &Path) -> io::Result<Option<Number>> {
    use std::os::windows::fs::OpenOptionsExt as _;
    use std::os::windows::io::AsRawHandle as _;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, GetFileInformationByHandle,
    };
    // Without a right to anything in it, which is in nobody's way.
    let open = std::fs::OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)?;
    let mut said = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle is open for as long as `open` is held, and `said`
    // is written before this returns.
    let done = unsafe { GetFileInformationByHandle(open.as_raw_handle().cast(), &mut said) };
    let index = u64::from(said.nFileIndexHigh) << 32 | u64::from(said.nFileIndexLow);
    Ok((done != 0 && index != 0).then(|| (said.dwVolumeSerialNumber.into(), index)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn another_folder_in_the_same_place_has_another_number() {
        let t = tempfile::tempdir().unwrap();
        let (garden, old) = (t.path().join("garden"), t.path().join("old"));
        fs::create_dir(&garden).unwrap();
        let first = number(&garden).unwrap();
        assert!(first.is_some());
        fs::write(garden.join("plan.md"), "one").unwrap();
        fs::create_dir(garden.join("notes")).unwrap();
        assert_eq!(number(&garden).unwrap(), first, "it is the same one");
        fs::rename(&garden, &old).unwrap();
        assert!(number(&garden).is_err(), "there is none");
        fs::create_dir(&garden).unwrap();
        assert_ne!(number(&garden).unwrap(), first);
        assert_eq!(number(&old).unwrap(), first);
    }
}
