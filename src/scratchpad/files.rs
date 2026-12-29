//! Files and folders that go with a note. A note made here names them by
//! their place on this computer and they are read as a copy is sent. Those
//! that come from another computer are kept in a folder of the note's own in
//! the data home, which goes with the last note that has them.

use crate::manifest::{self, Entry, Kind};
use crate::model::Os;
use crate::naming::windows_problem;
use crate::transfer::validate_rel;
use crate::units;
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use unicode_normalization::UnicodeNormalization;

mod known;
mod shelf;
pub use known::Known;
pub use shelf::{Kept, Load, Shelf};

/// The most files and folders one note has, all that is in a folder counted.
pub const MAX_ITEMS: usize = 10_000;
/// How deep a folder may go. Removing one holds a folder open for each level,
/// and a system lets an app hold only so many.
const MAX_DEPTH: usize = 64;
/// The most bytes they come to.
pub const MAX_BYTES: u64 = 4_000_000_000;

/// A file or folder of a note.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Attached {
    pub name: String,
    pub path: PathBuf,
    pub folder: bool,
    /// What it comes to and how many files are in it. None for a folder of
    /// this computer, which is only gone through as it is sent.
    pub bytes: Option<u64>,
    pub files: Option<u64>,
    /// What keeps a received one on this computer.
    #[serde(skip)]
    pub kept: Option<Arc<Kept>>,
}

impl Attached {
    /// The file or folder at `path` on this computer, or why no note can
    /// have it.
    pub fn look(path: &Path) -> Result<Attached, String> {
        let shown = path.display();
        if !path.is_absolute() {
            return Err(format!(
                "`{shown}` isn't a full path on this computer. Give it from the top of the disk."
            ));
        }
        let meta = std::fs::metadata(path).map_err(|e| unread(path, &e))?;
        if !meta.is_file() && !meta.is_dir() {
            return Err(format!("`{shown}` is neither a file nor a folder."));
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("`{shown}` has no name that another computer can read."))?;
        Ok(Attached {
            name: name.nfc().collect(),
            path: path.to_owned(),
            folder: meta.is_dir(),
            bytes: meta.is_file().then_some(meta.len()),
            files: meta.is_file().then_some(1),
            kept: None,
        })
    }
}

fn unread(path: &Path, e: &std::io::Error) -> String {
    let shown = path.display();
    match e.kind() {
        std::io::ErrorKind::NotFound => format!("There is nothing at `{shown}` any more."),
        std::io::ErrorKind::PermissionDenied => {
            format!("`{shown}` can't be read: permission denied.")
        }
        _ => format!("`{shown}` can't be read: {e}."),
    }
}

/// All that goes with a note: each file and folder by its path from the
/// note, a folder before what is in it, and where it is on this computer.
#[derive(Debug, Default, PartialEq)]
pub struct Parcel {
    pub items: Vec<Entry>,
    pub places: Vec<PathBuf>,
    pub bytes: u64,
    /// Links in the folders, and such things as sockets, which stay behind:
    /// a link leads to a place on this computer.
    pub left_out: u64,
}

/// Goes through `all`, which can take a while for a large folder.
pub fn gather(all: &[Attached]) -> Result<Parcel, String> {
    let mut parcel = Parcel::default();
    // Turned round, as the last one in is the first one out.
    let mut todo: Vec<(String, PathBuf, bool)> = Vec::new();
    for a in all.iter().rev() {
        todo.push((a.name.clone(), a.path.clone(), true));
    }
    while let Some((rel, path, top)) = todo.pop() {
        // One that its user chose may be a link to what they mean.
        let meta = match top {
            true => std::fs::metadata(&path),
            false => std::fs::symlink_metadata(&path),
        };
        let meta = meta.map_err(|e| unread(&path, &e))?;
        let kind = if meta.is_dir() {
            Kind::Dir
        } else if meta.is_file() {
            parcel.bytes = parcel.bytes.saturating_add(meta.len());
            Kind::File {
                size: meta.len(),
                mtime_ms: manifest::mtime_ms(&meta),
                exec: manifest::is_exec(&meta),
            }
        } else {
            parcel.left_out += 1;
            continue;
        };
        if parcel.items.len() == MAX_ITEMS {
            return Err(too_many());
        }
        if parcel.bytes > MAX_BYTES {
            return Err(too_large());
        }
        if meta.is_dir() {
            let mut inside = Vec::new();
            for e in std::fs::read_dir(&path).map_err(|e| unread(&path, &e))? {
                let e = e.map_err(|e| unread(&path, &e))?;
                let name = e.file_name();
                let Some(name) = name.to_str() else {
                    return Err(format!(
                        "`{}` has a name that another computer can't read. Rename it, then try \
                         again.",
                        e.path().display()
                    ));
                };
                let name: String = name.nfc().collect();
                inside.push((format!("{rel}/{name}"), e.path(), false));
            }
            inside.sort_by(|a, b| b.0.cmp(&a.0));
            todo.extend(inside);
        }
        parcel.items.push(Entry { rel, kind });
        parcel.places.push(path);
    }
    check(&parcel.items, Os::current())?;
    Ok(parcel)
}

fn too_many() -> String {
    format!(
        "A note takes at most {MAX_ITEMS} files and folders, with all that is in them. Add a \
         project for more, or pack them into one file."
    )
}

fn too_large() -> String {
    format!(
        "The files of a note come to at most {}. Add a project for more.",
        units::size(MAX_BYTES)
    )
}

/// Holds what goes with a note to what a computer that runs `os` can keep
/// under a folder of its own, whoever says what it is.
pub fn check(items: &[Entry], os: Os) -> Result<u64, String> {
    if items.len() > MAX_ITEMS {
        return Err(too_many());
    }
    let mut bytes = 0u64;
    let mut folders: HashSet<&str> = HashSet::new();
    let mut names = HashSet::new();
    for item in items {
        let rel = item.rel.as_str();
        let shown = crate::plain::line(rel);
        validate_rel(rel)?;
        if rel.chars().any(char::is_control) {
            return Err(format!("`{shown}` has a control character in its name."));
        }
        let name = rel.rsplit('/').next().unwrap_or(rel);
        if name.len() > 255 || rel.len() > 4096 {
            return Err(format!("`{shown}` has too long a name. Shorten it."));
        }
        if rel.split('/').count() > MAX_DEPTH {
            return Err(format!(
                "`{shown}` is in more than {MAX_DEPTH} folders. Move it out of some of them."
            ));
        }
        if os == Os::Windows && windows_problem(name).is_some() {
            return Err(format!(
                "`{shown}` has a name that Windows can't keep. Rename it, then try again."
            ));
        }
        if let Some((parent, _)) = rel.rsplit_once('/')
            && !folders.contains(parent)
        {
            return Err(format!("`{shown}` came without the folder it is in."));
        }
        // Disks on Windows and Macs take names that differ by case for one.
        let key = match os {
            Os::Linux => rel.to_owned(),
            Os::Windows | Os::MacOs => rel.nfc().collect::<String>().to_lowercase(),
        };
        if !names.insert(key) {
            return Err(format!(
                "Two of the files or folders have the name `{shown}`. Rename one, then try again."
            ));
        }
        match item.kind {
            Kind::Dir => {
                folders.insert(rel);
            }
            Kind::File { size, .. } => bytes = bytes.saturating_add(size),
            Kind::Symlink { .. } => {
                return Err(format!("`{shown}` is a link, which can't be kept."));
            }
        }
        if bytes > MAX_BYTES {
            return Err(too_large());
        }
    }
    Ok(bytes)
}

/// Copies `all` into the folder `to`, and replaces nothing there: a name
/// that is taken gets a number. Returns how many files that were. If one
/// can't be saved, none stay: a cut-off file would look like a whole one.
pub fn copy_into(all: &[Attached], to: &Path) -> Result<u64, String> {
    let mut made = Vec::new();
    let copied = copy_all(all, to, &mut made);
    if copied.is_err() {
        // Only what was made here. A folder that has got something else in it
        // since isn't empty, and stays.
        for (at, folder) in made.iter().rev() {
            let _ = match folder {
                true => std::fs::remove_dir(at),
                false => std::fs::remove_file(at),
            };
        }
    }
    copied
}

/// Copies them, adding each file and folder it makes to `made`.
fn copy_all(all: &[Attached], to: &Path, made: &mut Vec<(PathBuf, bool)>) -> Result<u64, String> {
    let mut count = 0;
    for a in all {
        let parcel = gather(std::slice::from_ref(a))?;
        let top = free_name(to, &a.name, a.folder);
        for (item, from) in parcel.items.iter().zip(&parcel.places) {
            // Its top folder or file has the name that was free.
            let at = match item.rel.split_once('/') {
                Some((_, rest)) => top.join(rest),
                None => top.clone(),
            };
            let unkept = |e: std::io::Error| format!("`{}` couldn't be saved: {e}.", at.display());
            let Kind::File { mtime_ms, exec, .. } = item.kind else {
                std::fs::create_dir(&at).map_err(unkept)?;
                made.push((at, true));
                continue;
            };
            let mut source = std::fs::File::open(from).map_err(|e| unread(from, &e))?;
            let mut file = std::fs::File::create_new(&at).map_err(unkept)?;
            made.push((at.clone(), false));
            std::io::copy(&mut source, &mut file).map_err(unkept)?;
            settle(&file, mtime_ms, exec).map_err(unkept)?;
            count += 1;
        }
    }
    Ok(count)
}

/// Gives a copy the time of its original, and lets it run if that did.
fn settle(file: &std::fs::File, mtime_ms: i64, exec: bool) -> std::io::Result<()> {
    if exec {
        crate::transfer::set_exec(file, true)?;
    }
    // A time that the disk can't hold isn't worth losing the file for.
    if let Ok(at) = crate::transfer::mtime::at(mtime_ms) {
        let _ = file.set_modified(at);
    }
    Ok(())
}

/// Where `name` can go in `dir`: `photo.jpg`, else `photo (2).jpg`.
fn free_name(dir: &Path, name: &str, folder: bool) -> PathBuf {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((stem, ext)) if !folder && !stem.is_empty() => (stem, format!(".{ext}")),
        _ => (name, String::new()),
    };
    let numbered = (2..).map(|n| format!("{stem} ({n}){ext}"));
    let mut names = std::iter::once(name.to_owned()).chain(numbered);
    let free = names.find(|n| std::fs::symlink_metadata(dir.join(n)).is_err());
    dir.join(free.unwrap_or_default())
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
