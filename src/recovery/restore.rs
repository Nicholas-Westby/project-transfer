//! Only the local user can restore. An occupied name always survives,
//! including a link, or a file created between the check and publication.

use super::{History, Version, disk};
use crate::transfer::{safe_join, validate_name};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

impl History {
    /// The original destination is resolved against a live project root.
    /// A copy goes directly into a folder the user chose on this computer.
    pub(crate) fn restore(&self, version: &Version, folder: Option<&Path>) -> io::Result<PathBuf> {
        let index = self.lock();
        match folder {
            None => self.check_root(&version.root)?,
            Some(out) if self.holds(out)? => {
                return Err(io::Error::other(
                    "Choose a folder outside recovery history.",
                ));
            }
            Some(_) => {}
        }
        if !disk::directory(&self.dir, false)?
            || !index.entries.iter().any(|(v, _)| **v == *version)
        {
            return Err(io::Error::other(
                "This version is no longer in recovery history.",
            ));
        }
        let (stored, data) = disk::open(&self.file(version.id))?;
        if stored != *version {
            return Err(io::Error::other(
                "The recovery entry changed. Refresh the list.",
            ));
        }
        let dest = match folder {
            None => {
                if !version.root.symlink_metadata()?.is_dir() {
                    return Err(io::Error::other(
                        "The project folder moved. Save a copy instead.",
                    ));
                }
                safe_join(&version.root, &version.rel)?
            }
            Some(root) => {
                let name = version.rel.rsplit('/').next().unwrap_or_default();
                validate_name(name).map_err(io::Error::other)?;
                root.join(name)
            }
        };
        let parent = dest
            .parent()
            .ok_or_else(|| io::Error::other("No destination folder."))?;
        fs::create_dir_all(parent)?;
        let mut tmp = tempfile::Builder::new();
        tmp.suffix(".pt-tmp");
        // For whoever the folder's other files are for, as a transfer
        // makes them: a temp file is otherwise this user's alone.
        #[cfg(unix)]
        tmp.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666));
        let mut tmp = tmp.tempfile_in(parent)?;
        if io::copy(
            &mut data.take(version.size.saturating_add(1)),
            tmp.as_file_mut(),
        )? != version.size
        {
            return Err(io::Error::other("The recovery copy is incomplete."));
        }
        tmp.as_file()
            .set_modified(crate::transfer::mtime::at(version.modified_ms)?)?;
        crate::transfer::apply::set_exec(tmp.as_file(), version.executable)?;
        tmp.as_file().sync_all()?;
        for n in 0..1000 {
            let path = if n == 0 {
                dest.clone()
            } else {
                alternate(&dest, n)
            };
            match crate::new_file::persist(tmp, &path) {
                Ok(()) => return Ok(path),
                Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => tmp = e.file,
                Err(e) => return Err(e.error),
            }
        }
        Err(io::Error::other(
            "Too many copies. Choose a different folder.",
        ))
    }
}

fn alternate(dest: &Path, n: usize) -> PathBuf {
    let base = dest.file_stem().unwrap_or_default().to_string_lossy();
    let ext = dest
        .extension()
        .map_or(String::new(), |s| format!(".{}", s.to_string_lossy()));
    let number = if n == 1 {
        String::new()
    } else {
        format!(" {n}")
    };
    dest.with_file_name(format!("{base} (recovered{number}){ext}"))
}
