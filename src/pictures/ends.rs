//! Whether a picture's file ends before its picture does, as after a copy
//! that broke off. What reads a JPEG makes up for what is missing in grey or
//! as a blur and says nothing, also of one inside a TIFF. Of every other
//! kind it fails then.

use super::kind::read_here;
use super::more::number;
use image::ImageFormat;

/// Whether the file that `bytes` are, of a picture that could be read, lacks
/// a part of it.
pub(super) fn too_soon(bytes: &[u8]) -> bool {
    match read_here(bytes) {
        Some((_, ImageFormat::Jpeg)) => end_of_jpeg(bytes).is_none(),
        Some((_, ImageFormat::Tiff)) => tiff_lacks(bytes).unwrap_or_default(),
        _ => false,
    }
}

/// Where a JPEG has its end mark, if it does. Every part before that says
/// how long it is, so that the mark of another picture in one, such as a
/// camera's small copy, isn't taken for its own. Only the pixels don't say:
/// an FF in them is followed by 0 or by the mark of a place to go on from,
/// D0 to D7. Whatever else follows one is the mark of the next part.
fn end_of_jpeg(bytes: &[u8]) -> Option<usize> {
    let mut at = 2;
    loop {
        at += bytes.get(at..)?.iter().position(|byte| *byte == 0xff)?;
        match *bytes.get(at + 1)? {
            0xd9 => return Some(at),
            // A mark can have more than one of them ahead of it.
            0xff => at += 1,
            0 | 1 | 0xd0..=0xd8 => at += 2,
            _ => at += 2 + number(bytes, at + 2, 2, false)?,
        }
    }
}

/// Whether a piece of the first picture in a TIFF, kept as a JPEG, goes on
/// past the end of the file.
fn tiff_lacks(bytes: &[u8]) -> Option<bool> {
    /// How the pieces are kept, and what says so where each is and how long:
    /// strips, or tiles.
    const KEPT_AS: usize = 259;
    const JPEG: usize = 7;
    const PIECES: [[usize; 2]; 2] = [[273, 279], [324, 325]];

    let little = bytes.starts_with(b"II");
    let number = |at, long| number(bytes, at, long, little);
    let first = number(4, 4)?;
    let count = number(first, 2)?;
    // Where the numbers are that the picture's list of facts has as `name`,
    // how long each is and how many there are.
    let find = |name: usize| {
        let mut all = (0..count).map(|n| first + 2 + 12 * n);
        let at = all.find(|at| number(*at, 2) == Some(name))?;
        let long = match number(at + 2, 2)? {
            3 => 2,
            4 => 4,
            _ => return None,
        };
        let many = number(at + 4, 4)?;
        // In the list itself, if it has the room.
        let from = match many <= 4 / long {
            true => at + 8,
            false => number(at + 8, 4)?,
        };
        Some((from, long, many))
    };
    let nth = |(from, long, _): (usize, usize, usize), n| number(from + n * long, long);
    if nth(find(KEPT_AS)?, 0)? != JPEG {
        return Some(false);
    }
    let mut pieces = PIECES
        .iter()
        .filter_map(|[at, long]| find(*at).zip(find(*long)));
    let (starts, longs) = pieces.next()?;
    for n in 0..starts.2 {
        if nth(starts, n)? + nth(longs, n)? > bytes.len() {
            return Some(true);
        }
    }
    Some(false)
}

#[cfg(test)]
#[path = "ends_tests.rs"]
mod tests;
