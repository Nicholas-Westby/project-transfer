//! Gives a finished temp file its name, and replaces nothing by that.
//!
//! A disk may have no such step, as a USB stick with exFAT or FAT hasn't on
//! a Mac. There the name is taken first, by an empty file, which fails where
//! something has it, and the finished one goes over that.

use std::fs::File;
use std::io;
use std::path::Path;
use tempfile::{NamedTempFile, PersistError};

/// Fails with `AlreadyExists` where `path` is taken. The temp file comes
/// back with every error, to try another name.
pub fn persist(temp: NamedTempFile, path: &Path) -> Result<(), PersistError> {
    match temp.persist_noclobber(path) {
        Ok(_) => Ok(()),
        Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => Err(e),
        Err(e) => over_empty(e.file, path),
    }
}

fn over_empty(file: NamedTempFile, path: &Path) -> Result<(), PersistError> {
    // Closed at once: Windows puts nothing over an open file.
    let empty = File::options().write(true).create_new(true).open(path);
    if let Err(error) = empty.map(drop) {
        return Err(PersistError { error, file });
    }
    let gone = |_: &PersistError| _ = std::fs::remove_file(path);
    file.persist(path).map(drop).inspect_err(gone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    /// Both ways, as few computers that run this have a disk for the other.
    #[test]
    fn a_file_gets_a_free_name_and_never_one_that_is_taken() {
        type Save = fn(NamedTempFile, &Path) -> Result<(), PersistError>;
        for save in [persist as Save, over_empty] {
            let dir = tempfile::tempdir().unwrap();
            let [free, taken] = ["free.json", "taken.json"].map(|n| dir.path().join(n));
            std::fs::write(&taken, "theirs").unwrap();
            let mut temp = NamedTempFile::new_in(dir.path()).unwrap();
            temp.write_all(b"mine").unwrap();
            let e = save(temp, &taken).unwrap_err();
            assert_eq!(e.error.kind(), io::ErrorKind::AlreadyExists);
            save(e.file, &free).unwrap();
            assert_eq!(std::fs::read(&taken).unwrap(), b"theirs");
            assert_eq!(std::fs::read(&free).unwrap(), b"mine");
            // Nothing else is left there.
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
        }
    }
}
