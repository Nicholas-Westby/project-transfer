//! Manifest types. Scanning and comparison are added by the manifest task.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Kind {
    File {
        size: u64,
        mtime_ms: i64,
        exec: bool,
    },
    Dir,
    Symlink {
        target: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    /// '/' separated, no leading slash.
    pub rel: String,
    pub kind: Kind,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Manifest {
    /// Sorted by `rel`.
    pub entries: Vec<Entry>,
    /// Rule numbers whose sibling file exists, even if the file itself
    /// was ignored. None on scans without conditions and on older peers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conditions: Option<crate::ignore_rules::Active>,
    /// One triggering file name per condition and directory. Other names
    /// never have to be stored or sent for an explanation.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub markers: crate::ignore_rules::explain::Markers,
    /// Whether the scan read the rules so (`IgnoreSpec::by_look`).
    #[serde(default)]
    pub by_look: bool,
    /// Ignored files under each existing directory ("" is the root), so a
    /// removed directory can report how many ignored files go with it.
    /// Files inside the folders in `ignored_dirs` are added once counted.
    pub ignored_in_dir: BTreeMap<String, u64>,
    /// How many of those the system or this app dropped there by itself
    /// (`ignore_rules::is_clutter`), or are pipes, sockets and the like, under
    /// each directory the same way.
    /// Only the computer that scanned asks, so it is never sent.
    #[serde(skip)]
    pub clutter_in_dir: BTreeMap<String, u64>,
    /// Ignored folders, sorted. A scan doesn't look inside them: counting
    /// their files walked all of them, though a transfer only needs the few
    /// that a removed folder takes along (see `transfer::ignored`). Older
    /// versions count every one instead and name none.
    #[serde(default)]
    pub ignored_dirs: Vec<String>,
    /// Files and folders whose names aren't valid UTF-8, as a Linux disk
    /// allows. A name travels as text, so these can't be sent, asked for or
    /// removed by name; their paths here have the bad bytes replaced and are
    /// only for showing. They count as ignored in `ignored_in_dir`, as they
    /// go with a folder that is removed. Sorted.
    #[serde(default)]
    pub not_utf8: Vec<String>,
    /// The disk keeps no executable bit (`exec_bit`), so that no file is
    /// listed with one, as on Windows. Older versions don't say.
    #[serde(default)]
    pub no_exec: bool,
    /// Which folder it is of: another one that is put in its place has
    /// another number. None on a disk that has none for its folders, or where
    /// the folder was replaced during the scan. Older versions don't say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<Number>,
    /// For a pass of a continuous push or pull: the files listed by the time
    /// that one sent them with, each by the one that the disk has instead
    /// (`Spare::times_as_sent`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub own_times: BTreeMap<String, i64>,
    /// Temp files an unfinished transfer left, as paths on this computer,
    /// for the next transfer into the folder to remove. Never sent.
    #[serde(skip)]
    pub leftovers: Vec<PathBuf>,
    /// A folder's list has a file otherwise than it is (`Reads`). Only for
    /// this computer's next scan, so never sent.
    #[serde(skip)]
    pub behind: bool,
}

impl Change {
    /// The path the change is about: what it writes or removes.
    pub fn rel(&self) -> &str {
        match self {
            Change::Add(e) | Change::TimestampOnly(e) => &e.rel,
            Change::Update { entry, .. } | Change::Replace { entry } => &entry.rel,
            Change::RemoveFile(rel) | Change::RemoveDir { rel, .. } => rel,
        }
    }

    /// Whether that path is a folder once the change is made, or was one
    /// for a removal.
    pub fn is_dir(&self) -> bool {
        match self {
            Change::Add(e) | Change::TimestampOnly(e) => e.kind == Kind::Dir,
            Change::Update { entry, .. } | Change::Replace { entry } => entry.kind == Kind::Dir,
            Change::RemoveFile(_) => false,
            Change::RemoveDir { .. } => true,
        }
    }
}

mod compare;
mod conditions;
mod exec_bit;
mod number;
mod reads;
mod scan;
mod spelling;

pub use compare::{Change, Plan, compare, resolve_hashes};
pub use number::Number;
pub(crate) use number::number;
pub(crate) use reads::Reads;
pub use scan::{Unopenable, hash_file, scan};
pub(crate) use scan::{is_exec, link_target, mtime_ms, scan_with};
pub use spelling::compose_for;
