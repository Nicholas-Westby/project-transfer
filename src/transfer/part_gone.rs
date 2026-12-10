//! Marks the errors that came while a folder was going. Removing one goes
//! file by file, so some of what it held may be gone by then, where every
//! other failure of a transfer leaves what was there as it was.

use std::{fmt, io};

/// The error a folder's removal stopped with, or one that came once the
/// folder was gone and before what replaces it was in place.
#[derive(Debug)]
struct PartGone(io::Error);

impl fmt::Display for PartGone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The disk's own words, as an error without the mark has them.
        self.0.fmt(f)
    }
}

impl std::error::Error for PartGone {}

/// `e` as an error that came while a folder was going.
pub(super) fn mark(e: io::Error) -> io::Error {
    io::Error::new(e.kind(), PartGone(e))
}

/// Whether `e` came while a folder was going, so that some of what the
/// folder held may be gone.
pub fn part_gone(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|inner| inner.is::<PartGone>())
}
