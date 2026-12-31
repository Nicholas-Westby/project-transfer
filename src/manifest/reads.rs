//! Where a scan has the size and the time of each file from.

use super::mtime_ms;
use std::fs::{DirEntry, Metadata, symlink_metadata};
use std::io;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Reads {
    /// From the file itself. Windows opens every one for that, which is
    /// nearly all that a scan takes there.
    #[default]
    Files,
    /// From the list of its folder, which is 20 times as fast on Windows.
    /// That list is behind where a program goes on writing a file that it
    /// keeps open, and where one with several names (hard links) was written
    /// by another of them. The other systems list names alone, so that each
    /// file is looked at here too.
    Lists,
}

impl Reads {
    pub(super) fn of(self, item: &DirEntry) -> io::Result<Metadata> {
        match self {
            Reads::Files => symlink_metadata(item.path()),
            Reads::Lists => item.metadata(),
        }
    }

    /// Whether the list of its folder has the file `item` otherwise than
    /// `meta` says it is.
    pub(super) fn behind(self, item: &DirEntry, meta: &Metadata) -> bool {
        let is = |m: &Metadata| (m.len(), mtime_ms(m));
        let looks = cfg!(windows) && self == Reads::Files && meta.is_file();
        looks && item.metadata().is_ok_and(|listed| is(&listed) != is(meta))
    }
}

#[cfg(test)]
#[path = "reads_tests.rs"]
mod tests;
