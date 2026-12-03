//! Running a push or pull end to end: preview first, then apply.

pub mod apply;
pub mod baseline;
pub mod batch;
mod case;
pub mod commands;
mod details;
mod execute;
pub mod home;
pub mod ignored;
mod leftovers;
pub mod link;
mod newer;
mod op;
mod paths;
mod prepare;
mod preview;
pub mod projects;
mod replaced;
mod scans;
pub mod sync;
pub mod sync_count;
mod unholdable;

pub use apply::{Applier, PendingFile};
pub use batch::BatchRequest;
pub use details::{Synced, set_peer_folder_path, sync_details};
pub use execute::execute;
pub use leftovers::clear_leftovers;
pub use op::Op;
pub use paths::{safe_join, validate_name, validate_rel};
pub use prepare::prepare;
pub use preview::{Counts, FolderPreview, LeftOut, Preview, Replaced, TransferRequest};
pub use replaced::replaced_folders;
pub use sync::prepare_sync;
pub use unholdable::drop_unholdable;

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
    /// File content bytes sent.
    pub bytes: u64,
    /// Removed entries (a removed folder counts once).
    pub removed: u64,
    pub took_ms: u64,
    /// (rel, reason) for entries that could not be applied.
    pub failures: Vec<(String, String)>,
    /// Files left as they were because their line was unticked.
    pub unticked: u64,
}
