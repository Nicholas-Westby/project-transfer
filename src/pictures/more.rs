//! What else is in a picture's file besides the picture that shows: a GIF
//! can move, a TIFF have pages and an icon come in several sizes. Two files
//! can have the first of them in common and differ in all the others, so
//! nobody may call such two the same.

use super::kind::read_here;
use image::ImageFormat;

/// Pictures in a file besides the one that shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum More {
    /// It moves, and shows as it starts.
    Moves,
    /// It has several, such as pages, of which the first one shows.
    Several,
    /// It has one in several sizes, of which the best shows: that with the
    /// most colours, and of those the largest.
    Sizes,
}

/// What the picture's file that `bytes` are, or start, holds besides. It
/// goes by how the file is put together and reads none of its pictures.
/// What makes no sense ends the file, as it does for whatever shows it.
pub fn more_in(bytes: &[u8]) -> Option<More> {
    let (_, format) = read_here(bytes)?;
    let (has, more) = match format {
        ImageFormat::Gif => (second_in_gif(bytes), More::Moves),
        ImageFormat::Png => (png_moves(bytes), More::Moves),
        ImageFormat::WebP => (webp_moves(bytes), More::Moves),
        ImageFormat::Tiff => (second_in_tiff(bytes), More::Several),
        ImageFormat::Ico => (number(bytes, 4, 2, true).map(|n| n > 1), More::Sizes),
        _ => return None,
    };
    has.unwrap_or_default().then_some(more)
}

/// The number in the `long` bytes at `at`, of which the first counts least
/// if they are `little` end first.
pub(super) fn number(bytes: &[u8], at: usize, long: usize, little: bool) -> Option<usize> {
    let part = bytes.get(at..at.checked_add(long)?)?;
    let add = |all: usize, byte: &u8| all << 8 | usize::from(*byte);
    Some(match little {
        true => part.iter().rev().fold(0, add),
        false => part.iter().fold(0, add),
    })
}

fn second_in_gif(bytes: &[u8]) -> Option<bool> {
    // How long the table of colours is that `flags` tell of.
    let colours = |flags: u8| match flags & 0x80 {
        0 => 0,
        _ => 3 << ((flags & 7) + 1),
    };
    let mut at = 13 + colours(*bytes.get(10)?);
    let mut pictures = 0;
    loop {
        match *bytes.get(at)? {
            // Something said of what follows.
            0x21 => at += 2,
            0x2c => {
                pictures += 1;
                if pictures > 1 {
                    return Some(true);
                }
                at += 11 + colours(*bytes.get(at + 9)?);
            }
            _ => return Some(false),
        }
        // Either goes on in pieces that start with how long they are, up to
        // an empty one.
        while let long @ 1.. = *bytes.get(at)? {
            at += 1 + usize::from(long);
        }
        at += 1;
    }
}

/// A PNG says ahead of its first pixels how many pictures it shows.
fn png_moves(bytes: &[u8]) -> Option<bool> {
    let mut at: usize = 8;
    loop {
        let long = number(bytes, at, 4, false)?;
        match bytes.get(at + 4..at + 8)? {
            b"acTL" => return Some(number(bytes, at + 8, 4, false)? > 1),
            b"IDAT" | b"IEND" => return Some(false),
            _ => at = at.checked_add(long)?.checked_add(12)?,
        }
    }
}

/// A WebP with anything special to it starts with what that is.
fn webp_moves(bytes: &[u8]) -> Option<bool> {
    Some(bytes.get(12..16)? == b"VP8X" && bytes.get(20)? & 2 != 0)
}

/// Each picture's list of facts ends with where the next one's is.
fn second_in_tiff(bytes: &[u8]) -> Option<bool> {
    let little = bytes.starts_with(b"II");
    let number = |at, long| number(bytes, at, long, little);
    let first = number(4, 4)?;
    let facts = number(first, 2)?;
    let after = first.checked_add(2 + 12 * facts)?;
    Some(number(after, 4)? != 0)
}

#[cfg(test)]
#[path = "more_tests.rs"]
mod tests;
