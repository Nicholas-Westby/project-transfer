//! Writes a mirror to disk without ever leaving a half-written file.

use super::case::{match_accents, match_case};
use super::mtime;
use super::part_gone::mark;
use super::paths::{invalid, safe_join};
use super::unlink::unlink;
use super::written::Written;
use crate::ignore_rules::TEMP_SUFFIX;
use crate::manifest::is_exec;
use crate::recovery::Capture;
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use tracing::info;

/// Keeps "<name>.<rand>.pt-tmp" under the usual 255-byte name limit.
const TEMP_NAME_KEEP: usize = 200;

/// Windows refuses to delete a read-only file, rename over one or open one
/// for writing (which setting its time does), and Git makes its object files
/// read-only; the mirror must change them like any other. Elsewhere the
/// file's own mode stops none of these.
#[cfg(windows)]
fn make_writable(path: &Path) {
    if let Ok(m) = std::fs::symlink_metadata(path)
        && m.is_file()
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
fn make_writable(_path: &Path) {}

/// Removes whatever is at `path` without following a link. Missing is fine.
fn clear(path: &Path) -> io::Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(path).map_err(mark),
        Ok(_) => {
            make_writable(path);
            unlink(path)
        }
        // A file where a parent folder should be also means nothing to remove.
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(())
        }
        Err(e) => Err(e),
    }
}

fn temp_beside(dest: &Path) -> PathBuf {
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut cut = name.len().min(TEMP_NAME_KEEP);
    while !name.is_char_boundary(cut) {
        cut -= 1;
    }
    let rand = &uuid::Uuid::new_v4().simple().to_string()[..8];
    dest.with_file_name(format!("{}.{rand}{TEMP_SUFFIX}", &name[..cut]))
}

pub struct Applier {
    root: PathBuf,
    /// Files and folders this transfer wrote or made, which no removal of
    /// another spelling of their names may delete.
    written: Written,
    recovery: Option<std::sync::Arc<Capture>>,
}

/// A file being received. Dropping it without `finish` deletes the temp file,
/// so the destination keeps its old content.
pub struct PendingFile {
    file: Option<File>,
    tmp: PathBuf,
    dest: PathBuf,
    written: Written,
    recovery: Option<std::sync::Arc<Capture>>,
}

impl Applier {
    pub fn new(root: PathBuf) -> Applier {
        Applier {
            root,
            written: Written::default(),
            recovery: None,
        }
    }

    pub(crate) fn receiving(
        root: PathBuf,
        store: &crate::store::Store,
        project: &crate::model::Project,
    ) -> io::Result<Self> {
        store.recovery.check_root(&root)?;
        let recovery = Some(std::sync::Arc::new(store.recovery.capture(&root, project)));
        Ok(Self {
            recovery,
            ..Self::new(root)
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether this transfer wrote or made what is at `rel`, under any
    /// spelling.
    pub(crate) fn wrote(&self, rel: &str) -> bool {
        let path = safe_join(&self.root, rel);
        path.is_ok_and(|p| self.written.name_of(&p).is_some())
    }

    /// How many files the recovery history has from this transfer.
    pub(crate) fn kept(&self) -> u64 {
        self.recovery.as_ref().map_or(0, |r| r.saved())
    }

    pub fn begin_file(&self, rel: &str) -> io::Result<PendingFile> {
        let dest = safe_join(&self.root, rel)?;
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = temp_beside(&dest);
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        Ok(PendingFile {
            file: Some(file),
            tmp,
            dest,
            written: self.written.clone(),
            recovery: self.recovery.clone(),
        })
    }

    pub fn make_dir(&self, rel: &str) -> io::Result<()> {
        self.make_dir_by(rel, |path| std::fs::create_dir_all(path))
    }

    /// `make_dir`, with the step that makes the folder given, so that a
    /// test can have it fail as a full disk would.
    fn make_dir_by(&self, rel: &str, make: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
        let path = safe_join(&self.root, rel)?;
        let aside = match std::fs::symlink_metadata(&path) {
            Ok(m) if m.is_dir() => {
                match_case(&path);
                self.written.note(&path);
                return Ok(());
            }
            // A file or link of that name moves aside and goes once the
            // folder is there, so one that can't be made costs nothing.
            Ok(_) => {
                if let Some(r) = &self.recovery {
                    r.before(&path, false)?;
                }
                let aside = temp_beside(&path);
                std::fs::rename(&path, &aside)?;
                Some(aside)
            }
            Err(_) => None,
        };
        match (make(&path), aside) {
            (Ok(()), Some(aside)) => {
                make_writable(&aside);
                // Left behind, it is a temp file the next transfer clears.
                let _ = unlink(&aside);
            }
            (Err(e), Some(aside)) => {
                let _ = std::fs::rename(&aside, &path);
                return Err(e);
            }
            (made, None) => made?,
        }
        self.written.note(&path);
        Ok(())
    }

    pub fn make_symlink(&self, rel: &str, target: &str) -> io::Result<()> {
        let path = safe_join(&self.root, rel)?;
        #[cfg(unix)]
        {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            // Made aside and renamed in, so the old entry stays until the
            // new one exists: a link that can't be made costs nothing.
            let tmp = temp_beside(&path);
            std::os::unix::fs::symlink(target, &tmp)?;
            if let Some(r) = &self.recovery {
                r.before(&path, false).inspect_err(|_| {
                    let _ = std::fs::remove_file(&tmp);
                })?;
            }
            let placed = match std::fs::symlink_metadata(&path) {
                // With the folder gone, a failure leaves neither it nor
                // the link.
                Ok(m) if m.is_dir() => std::fs::remove_dir_all(&path)
                    .and_then(|()| std::fs::rename(&tmp, &path))
                    .map_err(mark),
                _ => std::fs::rename(&tmp, &path),
            };
            placed.inspect_err(|_| {
                let _ = std::fs::remove_file(&tmp);
            })?;
            self.written.note(&path);
            Ok(())
        }
        #[cfg(not(unix))]
        {
            let _ = (path, target);
            Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "symbolic links are skipped on Windows",
            ))
        }
    }

    pub fn set_mtime(&self, rel: &str, mtime_ms: i64) -> io::Result<()> {
        let path = safe_join(&self.root, rel)?;
        if !std::fs::symlink_metadata(&path)?.is_file() {
            return Err(invalid(format!("\"{rel}\" is not a file")));
        }
        make_writable(&path);
        mtime::set(&path, mtime_ms)
    }

    /// Removes a file, link or whole folder; `is_dir` is the sender's view
    /// and the disk decides, since the mirror wants it gone either way.
    /// Whatever this transfer wrote stays, under any spelling.
    pub fn remove(&self, rel: &str, is_dir: bool) -> io::Result<()> {
        let _ = is_dir;
        let path = safe_join(&self.root, rel)?;
        if let Some(name) = self.written.name_of(&path) {
            match_accents(&path, &name);
            info!(
                "kept {rel:?} in {}: this transfer just wrote it under another spelling",
                self.root.display()
            );
            return Ok(());
        }
        if let Some(r) = &self.recovery {
            r.before(&path, true)?;
        }
        clear(&path)
    }
}

impl PendingFile {
    pub fn write(&mut self, b: &[u8]) -> io::Result<()> {
        match &mut self.file {
            Some(f) => f.write_all(b),
            None => Err(io::Error::other("the file was already finished")),
        }
    }

    /// `exec` None keeps the bit of the file this one replaces, for a sender
    /// that can't say whether it runs; a file new here gets none.
    pub fn finish(mut self, mtime_ms: i64, exec: Option<bool>) -> io::Result<()> {
        let file = self
            .file
            .take()
            .ok_or_else(|| io::Error::other("the file was already finished"))?;
        file.sync_all()?;
        let exec = exec.unwrap_or_else(|| {
            std::fs::symlink_metadata(&self.dest).is_ok_and(|m| m.is_file() && is_exec(&m))
        });
        set_exec(&file, exec)?;
        drop(file);
        // Set after closing so no later write can move it.
        mtime::set(&self.tmp, mtime_ms)?;
        if let Some(r) = &self.recovery {
            r.before(&self.dest, false)?;
        }
        let was_dir = std::fs::symlink_metadata(&self.dest).is_ok_and(|m| m.is_dir());
        if was_dir {
            std::fs::remove_dir_all(&self.dest).map_err(mark)?;
        }
        make_writable(&self.dest);
        // With the folder gone, a failure leaves neither it nor the file.
        std::fs::rename(&self.tmp, &self.dest).map_err(|e| if was_dir { mark(e) } else { e })?;
        match_case(&self.dest);
        self.written.note(&self.dest);
        Ok(())
    }
}

#[cfg(unix)]
pub(crate) fn set_exec(file: &File, exec: bool) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = file.metadata()?.permissions();
    let mode = perms.mode();
    // Execute follows read, so the umask that shaped read still applies.
    let mode = if exec {
        mode | ((mode & 0o444) >> 2)
    } else {
        mode & !0o111
    };
    perms.set_mode(mode);
    file.set_permissions(perms)
}

#[cfg(not(unix))]
pub(crate) fn set_exec(_file: &File, _exec: bool) -> io::Result<()> {
    Ok(())
}

impl Drop for PendingFile {
    fn drop(&mut self) {
        // Still open means not finished; after a successful rename the temp
        // path no longer exists and this is a no-op.
        self.file.take();
        if std::fs::symlink_metadata(&self.tmp).is_ok() {
            let _ = std::fs::remove_file(&self.tmp);
        }
    }
}

#[cfg(test)]
#[path = "apply_fold_tests.rs"]
mod fold_tests;
#[cfg(test)]
#[path = "apply_kept_tests.rs"]
mod kept_tests;
#[cfg(test)]
#[path = "apply_link_tests.rs"]
mod link_tests;
#[cfg(test)]
#[path = "apply_part_tests.rs"]
mod part_tests;
#[cfg(test)]
#[path = "apply_tests.rs"]
mod tests;
