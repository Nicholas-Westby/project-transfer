//! Running a push or pull end to end: preview first, then apply.

pub mod apply;
mod as_scanned;
pub mod baseline;
pub mod batch;
mod case;
pub mod changed;
pub mod check;
pub mod chosen;
mod clashes;
pub mod commands;
pub mod compare;
pub mod continuous;
mod details;
mod execute;
pub mod home;
pub mod ignored;
pub mod inventory;
mod leftovers;
pub mod link;
pub mod listed;
mod look;
pub use look::FolderMissing;
mod look_folders;
pub(crate) mod mtime;
mod newer;
mod op;
mod part_gone;
mod paths;
pub mod places;
mod prepare;
mod preview;
pub mod projects;
mod recorded;
pub(crate) mod records;
mod replaced;
mod respelled;
mod rounded;
mod scans;
pub mod seen;
mod sides;
pub mod status;
pub mod sync;
mod sync_choice;
pub mod sync_count;
mod takes;
mod theirs;
mod unattended;
mod unholdable;
mod unlink;
mod written;

pub(crate) use apply::set_exec;
pub use apply::{Applier, PendingFile};
pub use as_scanned::Bound;
pub(crate) use as_scanned::{AsScanned, ByPass};
pub use batch::BatchRequest;
pub use clashes::Apart;
pub use details::{Synced, set_peer_folder_path, sync_details};
pub use execute::execute;
pub use leftovers::clear_leftovers;
pub use op::Op;
pub use paths::{safe_join, validate_name, validate_rel};
pub use prepare::prepare;
pub use preview::{Counts, FolderPreview, Ignored, LeftOut, Preview, Replaced, TransferRequest};
pub use replaced::replaced_folders;
pub use sync::prepare_sync;
pub use theirs::Stage;
pub use unattended::{
    OnlyHere, both_had, brought_back, only_here, prepare_unseen, taken, whole, whole_but_programs,
};
pub use unholdable::drop_unholdable;

use crate::net::Place;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq)]
pub enum Progress {
    Started {
        total_files: u64,
        total_bytes: u64,
    },
    /// `bytes_done` counts the whole transfer so far.
    File {
        rel: String,
        bytes_done: u64,
    },
    Done(Summary),
    Failed(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    /// Files and links written, plus files whose time was fixed.
    pub files: u64,
    /// Folders made, which are none of those.
    pub folders: u64,
    /// File content bytes sent.
    pub bytes: u64,
    /// Removed entries (a removed folder counts once).
    pub removed: u64,
    pub took_ms: u64,
    /// Entries that could not be applied, each with why and where.
    pub failures: Vec<Failure>,
    /// Files left as they were because their line was unticked.
    pub unticked: u64,
}

/// An entry a transfer could not write, change or remove.
#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    /// The name of the folder `rel` is a path in.
    pub folder: String,
    pub rel: String,
    pub why: String,
    /// On this computer or the other one: the same words can come from
    /// either.
    pub place: Place,
    /// Whether a folder here was going when it failed. Removing one goes
    /// file by file, so some of what it held may be gone; any other
    /// failure left its path as it was.
    pub part_gone: bool,
}

/// Where each line that failed in a transfer went wrong, by its folder's name
/// and its path. An answer asks this of every line it names, so it is
/// made once and not read through for each.
#[derive(Debug, Default)]
pub struct Failed<'a> {
    lines: HashMap<(&'a str, &'a str), (Place, bool)>,
    folders: HashSet<&'a str>,
}

impl<'a> Failed<'a> {
    pub fn of(failures: &'a [Failure]) -> Failed<'a> {
        let mut failed = Failed::default();
        for f in failures {
            failed.folders.insert(&f.folder);
            let line = failed.lines.entry((&f.folder, &f.rel));
            let (place, part_gone) = line.or_insert((f.place, false));
            // Only a failure on this computer can have changed what is
            // here, so that one is the one to know of.
            if f.place == Place::Here {
                *place = Place::Here;
            }
            *part_gone |= f.part_gone;
        }
        failed
    }

    /// Where the line at `rel` of `folder` failed, if it did.
    pub fn at(&self, folder: &str, rel: &str) -> Option<Place> {
        self.lines.get(&(folder, rel)).map(|(place, _)| *place)
    }

    /// Whether the line at `rel` of `folder` failed while a folder here
    /// was going, so that some of what the folder held may be gone.
    pub fn part_gone(&self, folder: &str, rel: &str) -> bool {
        self.lines
            .get(&(folder, rel))
            .is_some_and(|(_, part)| *part)
    }

    /// Whether any line of `folder` failed.
    pub fn in_folder(&self, folder: &str) -> bool {
        self.folders.contains(folder)
    }
}

/// The transfer stopped because it was cancelled, which happened nowhere
/// in particular.
#[derive(Debug)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("The transfer was cancelled. Files already copied stay in place.")
    }
}

impl std::error::Error for Cancelled {}
