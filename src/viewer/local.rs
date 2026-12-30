//! This computer's own copy of a file, read to show it.

use super::Opener;
use super::media::{Got, MOST_HERE, Why, worth_all};
use crate::manifest::mtime_ms;
use crate::net::FilePart;
use crate::pictures::sides_in;
use crate::pictures::still::{self, Ask};
use crate::protocol::MAX_PART;
use crate::transfer::safe_join;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// Reads this computer's copy of `rel` in the folder at `root`, as the
/// other computer reads its own: never through a link and never outside the
/// folder. Of a text only the start is read. Blocks; call it off the UI
/// thread.
pub fn read_local(root: &Path, rel: &str, opener: Opener, ask: Ask) -> Result<Got, String> {
    let gone = || {
        let again = match opener {
            Opener::Preview(_) => "Cancel the preview and start it again",
            Opener::Page(_) => "Close this and choose Check now",
        };
        format!("\"{rel}\" is no longer a file here. {again} to see what changed.")
    };
    let path = safe_join(root, rel).map_err(|e| e.to_string())?;
    let meta = std::fs::symlink_metadata(&path).map_err(|_| gone())?;
    if meta.file_type().is_symlink() {
        return Err(format!(
            "\"{rel}\" is a link here, not a file, so there is nothing to show."
        ));
    }
    if !meta.is_file() {
        return Err(gone());
    }
    look_at(&path, ask).map_err(|e| {
        format!("Could not read \"{rel}\" here: {e}. Close this and try again in a moment.")
    })
}

/// What the file at `path` shows to who asks, wherever it is. Blocks.
pub fn look_at(path: &Path, ask: Ask) -> io::Result<Got> {
    look(path, File::open(path)?, ask)
}

/// The start of `file`, or all of it where it is a picture, and never more
/// than `most` bytes. Blocks.
pub fn part_of(mut file: File, most: u64) -> io::Result<FilePart> {
    let meta = file.metadata()?;
    let mut part = FilePart {
        size: meta.len(),
        mtime_ms: mtime_ms(&meta),
        bytes: Vec::new(),
    };
    let start = MAX_PART.min(most);
    file.by_ref().take(start).read_to_end(&mut part.bytes)?;
    if worth_all(&part, most) {
        let more = most - part.bytes.len() as u64;
        file.take(more).read_to_end(&mut part.bytes)?;
        // It may have changed since it was opened, and this is all of it.
        part.size = part.bytes.len() as u64;
    }
    Ok(part)
}

/// What the file at `path` shows to who asks, open as `file`. Blocks.
pub fn look(path: &Path, file: File, ask: Ask) -> io::Result<Got> {
    let part = part_of(file, MOST_HERE)?;
    let sides = sides_in(&part.bytes);
    let got = Got::of_wanted(part, ask.wanted);
    let Some(kind) = got.lacks_still() else {
        return Ok(got);
    };
    if still::waits(path, kind, ask.by) {
        return Ok(got.lacking(Why::Unasked));
    }
    Ok(match still::of(path, kind, ask) {
        Ok(still) => got.with(still.map(|p| p.sized(sides))),
        Err(_) => got.lacking(Why::Late),
    })
}

#[cfg(test)]
#[path = "local_tests.rs"]
mod tests;
