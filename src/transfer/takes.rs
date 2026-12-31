//! What goes from this computer's disk as a transfer writes there. A version
//! of each file is kept first (`recovery`). A pass of a continuous push or
//! pull, which nobody looks over, also takes nothing that its own scan
//! didn't find. Keeping a version of a large file takes a while in which its
//! user goes on, so a pass looks once more after it, and has a folder go file
//! by file.

use super::as_scanned::ByPass;
use super::part_gone::mark;
use super::unlink::{make_writable, unlink};
use super::written::Written;
use crate::ignore_rules::is_clutter;
use crate::recovery::{Capture, STOPPED};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// Shared by an `Applier` and the files it is receiving.
#[derive(Clone, Default)]
pub(super) struct Takes {
    /// Files and folders this transfer wrote or made, which no removal of
    /// another spelling of their names may delete.
    pub(super) written: Written,
    pub(super) recovery: Option<Arc<Capture>>,
    pass: Option<ByPass>,
    over: CancellationToken,
}

impl Takes {
    pub(super) fn keeping(recovery: Capture) -> Takes {
        Takes {
            recovery: Some(Arc::new(recovery)),
            ..Default::default()
        }
    }

    pub(super) fn for_pass(self, pass: ByPass) -> Takes {
        let of_pass = |r: Arc<Capture>| {
            let r = (*r).clone();
            Arc::new(r.for_pass(pass.spare.clone()))
        };
        Takes {
            recovery: self.recovery.map(of_pass),
            pass: Some(pass),
            ..self
        }
    }

    pub(super) fn until(self, over: CancellationToken) -> Takes {
        let until = |r: Arc<Capture>| Arc::new((*r).clone().until(over.clone()));
        Takes {
            recovery: self.recovery.map(until),
            over,
            ..self
        }
    }

    pub(super) fn taken(&self) -> u64 {
        self.pass.as_ref().map_or(0, |p| p.taken.load(Relaxed))
    }

    /// Whether all that is at `path` is as the scan of a pass found it, or
    /// was put there by one.
    fn as_found(&self, path: &Path) -> io::Result<bool> {
        let Some(pass) = &self.pass else {
            return Ok(true);
        };
        let own = |p: &Path| self.written.name_of(p).is_some() || pass.spare.left_it(p);
        pass.found.still(path, &own)
    }

    /// Fails where a pass would write over what its scan didn't find at
    /// `path`, or bring back what its user took away since.
    pub(super) fn may_write(&self, path: &Path) -> io::Result<()> {
        let had = self.pass.as_ref().is_some_and(|p| p.found.had(path));
        let away = had && path.symlink_metadata().is_err_and(|e| nothing(&e));
        match !away && self.as_found(path)? {
            true => Ok(()),
            false => Err(changed()),
        }
    }

    /// Fails once the transfer is over: what it was at stays as it is.
    fn goes_on(&self) -> io::Result<()> {
        match self.over.is_cancelled() {
            true => Err(io::Error::other(STOPPED)),
            false => Ok(()),
        }
    }

    /// Makes room for what gets its name at `path` right after this: a
    /// folder there goes, and of a file a version is kept. Returns whether
    /// it was a folder.
    pub(super) fn make_room(&self, path: &Path) -> io::Result<bool> {
        self.goes_on()?;
        self.may_write(path)?;
        if !is_folder(path) {
            self.keep(path, false)?;
            return Ok(false);
        }
        match self.folder(path, false)? {
            true => Ok(true),
            // It stays with what just came into it.
            false => Err(mark(changed())),
        }
    }

    /// Takes away the file, link or folder at `path`. Missing is fine.
    pub(super) fn away(&self, path: &Path) -> io::Result<()> {
        self.goes_on()?;
        if !self.as_found(path)? {
            return Err(changed());
        }
        if is_folder(path) {
            // One that stays for what came into it just now is no failure:
            // the next pass finds it as it is.
            self.folder(path, true)?;
            return Ok(());
        }
        self.keep(path, true)?;
        self.took(path)
    }

    /// Removes the file or link at `path`. Missing is fine.
    fn took(&self, path: &Path) -> io::Result<()> {
        make_writable(path);
        match unlink(path) {
            Err(e) if nothing(&e) => Ok(()),
            Err(e) => Err(e),
            Ok(()) => {
                if let Some(p) = &self.pass {
                    p.taken.fetch_add(1, Relaxed);
                }
                Ok(())
            }
        }
    }

    /// Keeps a version of what is at `path`, which goes right after this.
    fn keep(&self, path: &Path, removed: bool) -> io::Result<()> {
        let Some(r) = &self.recovery else {
            return Ok(());
        };
        r.before(path, removed)?;
        match self.as_found(path)? {
            true => Ok(()),
            false => Err(changed()),
        }
    }

    /// Takes the folder at `path` with all that is in it. False where a pass
    /// left something there, and the folder with it.
    fn folder(&self, path: &Path, removed: bool) -> io::Result<bool> {
        if self.pass.is_some() {
            // It can have very many files.
            let one = &mut |p: &Path| {
                self.goes_on()?;
                self.one(p, removed)
            };
            return each(path, one).map_err(mark);
        }
        self.keep(path, removed)?;
        std::fs::remove_dir_all(path).map_err(mark)?;
        Ok(true)
    }

    /// Takes one file or link out of a folder that goes. False where it isn't
    /// what the scan found.
    fn one(&self, path: &Path, removed: bool) -> io::Result<bool> {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        // What the system drops there by itself is in no scan.
        let goes = || Ok::<_, io::Error>(is_clutter(&name) || self.as_found(path)?);
        if !goes()? {
            return Ok(false);
        }
        if let Some(r) = &self.recovery {
            r.before(path, removed)?;
            if !goes()? {
                return Ok(false);
            }
        }
        self.took(path)?;
        Ok(true)
    }
}

/// Takes the folder at `dir` with all that is in it, a file or link at a
/// time by `one`, which says whether it went. False where something stays,
/// and the folder with it.
fn each(dir: &Path, one: &mut dyn FnMut(&Path) -> io::Result<bool>) -> io::Result<bool> {
    let inside = match std::fs::read_dir(dir) {
        Ok(items) => items.collect::<io::Result<Vec<_>>>()?,
        Err(e) if nothing(&e) => return Ok(true),
        Err(e) => return Err(e),
    };
    let mut all = true;
    for item in inside {
        let path = item.path();
        all &= match item.file_type()?.is_dir() {
            true => each(&path, one)?,
            false => one(&path)?,
        };
    }
    Ok(all && emptied(dir)?)
}

/// Never by what a link leads to.
fn is_folder(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_dir())
}

/// Whether `e` says that nothing is there. So does a file where a parent
/// folder should be.
pub(super) fn nothing(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

/// Removes the folder at `dir`, whose files all went. False where one came
/// in just now.
fn emptied(dir: &Path) -> io::Result<bool> {
    /// Windows can list a file for as long as another program has it open.
    const TRIES: u32 = 10;
    let there = |dir: &Path| -> io::Result<Vec<PathBuf>> {
        let items = std::fs::read_dir(dir)?.map(|i| i.map(|i| i.path()));
        items.collect()
    };
    make_writable(dir);
    for tried in 0.. {
        match std::fs::remove_dir(dir) {
            Err(e) if e.kind() == io::ErrorKind::DirectoryNotEmpty => {
                let left = there(dir)?;
                if tried == TRIES || left.iter().any(|p| p.symlink_metadata().is_ok()) {
                    return Ok(false);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) if !nothing(&e) => return Err(e),
            _ => break,
        }
    }
    Ok(true)
}

/// Shown on the computer that started the pass, whichever way it goes.
fn changed() -> io::Error {
    io::Error::other(
        "The copy on the receiving computer changed just now, so it was left as it is.",
    )
}

#[cfg(test)]
#[path = "takes_tests.rs"]
mod tests;
