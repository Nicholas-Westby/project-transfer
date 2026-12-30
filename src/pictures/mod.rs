//! Pictures: read from a file's bytes, or made by the system of a file this
//! app can't read itself, such as a video (`still`), and what differs
//! between two (`compare`).
//!
//! All of it can take a moment, so none of it belongs on the window's
//! thread, and nothing here does anything for a file that nobody opened.

mod colors;
pub mod compare;
mod copies;
mod decode;
mod ends;
pub mod heat;
pub mod kind;
mod more;
mod places;
#[cfg(test)]
pub(crate) mod samples;
mod sent;
mod shrink;
pub mod still;

pub use compare::{Compared, Fit, Verdict, compare};
pub use copies::Copies;
use egui::ColorImage;
pub use kind::{Kind, Sort};
pub use more::{More, more_in};
pub use places::Place;
pub use sent::png_within;

/// How long a side of a picture that shows is at most, in pixels, as a
/// graphics card may take none that are longer, and how many it has in all:
/// no window has more, and a long page has enough to be read.
const LONGEST: usize = 8_192;
const LARGEST: usize = 4_096 * 4_096;
/// The largest picture this app reads: that of a phone's camera with 50
/// megapixels.
pub const MAX_PIXELS: u64 = 50_000_000;

/// Why a file doesn't show as a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// It is none this app reads.
    NotOne,
    /// It has more pixels than this app takes on.
    TooLarge,
    /// It starts as one, and what follows makes no sense, or ends too soon
    /// for anything to show.
    Damaged,
    /// Its turn came once nobody wanted it any more.
    Unwanted,
}

/// A picture ready to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// What its file is.
    pub kind: Kind,
    /// As wide and high as its file has it, where that is known: the system
    /// doesn't say how large a video is that it made a still of.
    pub size: Option<[u32; 2]>,
    /// What is behind it shows through some of it.
    pub see_through: bool,
    /// What its file has besides, as far as that was read.
    pub more: Option<More>,
    /// Its file ends before it does, and it shows as far as that goes.
    pub cut_short: bool,
    pub pixels: Copies,
    /// None where its pixels aren't those of its file, as with a still.
    digest: Option<decode::Digest>,
}

/// Whether this app takes on a picture so wide and high.
pub fn fits(sides: [u32; 2]) -> bool {
    pixels(sides) <= MAX_PIXELS
}

/// How large a picture of `size` is that shows.
fn shown_size(size: [usize; 2]) -> [usize; 2] {
    shrink::fitted(size, LONGEST, LARGEST)
}

/// How many pixels a picture so wide and high has.
pub fn pixels([wide, high]: [u32; 2]) -> u64 {
    u64::from(wide) * u64::from(high)
}

/// How large the picture is that a file starts with, as far as `bytes`, its
/// start, say.
pub fn sides_in(bytes: &[u8]) -> Option<[u32; 2]> {
    decode::sides(bytes)
}

impl Picture {
    /// Reads the picture in `bytes`, which are all of its file.
    pub fn read(bytes: &[u8]) -> Result<Picture, Unread> {
        Picture::read_for(bytes, &|| true)
    }

    /// The same for who may be gone once its turn comes, and then it isn't
    /// `wanted` any more.
    pub fn read_for(bytes: &[u8], wanted: &dyn Fn() -> bool) -> Result<Picture, Unread> {
        let read = decode::decode(bytes, wanted)?;
        Ok(Picture {
            kind: read.kind,
            size: Some(read.size),
            see_through: read.see_through,
            more: more_in(bytes),
            cut_short: ends::too_soon(bytes),
            pixels: Copies::of(read.image),
            digest: Some(read.digest),
        })
    }

    /// `image`, which stands for a file of `kind`.
    pub fn still(kind: Kind, image: ColorImage) -> Picture {
        let size = shown_size(image.resolution());
        let image = match size == image.resolution() {
            true => image,
            false => shrink::smaller(&image, size),
        };
        Picture {
            kind,
            size: None,
            see_through: image.pixels().iter().any(|p| p.a() < 255),
            more: None,
            cut_short: false,
            pixels: Copies::of(image),
            digest: None,
        }
    }

    /// The same with no side longer than `most` pixels, if it has one that
    /// is.
    pub fn within(&self, most: usize) -> Option<Picture> {
        let size = self.pixels.largest().resolution();
        let to = shrink::within(size, most);
        if to == size {
            return None;
        }
        // Half of it is made already, or half of that.
        let long = to[0].max(to[1]) as f32;
        let nearest = self.pixels.for_side(long, usize::MAX);
        Some(Picture {
            pixels: Copies::of(shrink::smaller(nearest, to)),
            digest: None,
            ..self.clone()
        })
    }

    /// The same, which another computer made of its file of `kind`.
    pub fn of(self, kind: Kind) -> Picture {
        Picture {
            kind,
            more: None,
            digest: None,
            ..self
        }
    }

    /// The same, of a file that has the picture so wide and high.
    pub fn sized(self, size: Option<[u32; 2]>) -> Picture {
        Picture { size, ..self }
    }

    /// Whether it stands for all there is to see in its file: it has every
    /// pixel of it, and the file no other picture.
    pub fn whole(&self) -> bool {
        self.exact() && self.more.is_none()
    }

    /// Whether every pixel is as its file has it, and none is missing there.
    pub fn exact(&self) -> bool {
        !self.is_still() && !self.cut_short
    }

    /// Whether it isn't its file's own picture, but one that a system made
    /// of the file, or a smaller copy.
    pub fn is_still(&self) -> bool {
        self.digest.is_none()
    }

    /// Whether every pixel of it is the same as in `other`, as far as the
    /// two files tell.
    pub fn same_as(&self, other: &Picture) -> bool {
        self.exact() && other.exact() && self.digest == other.digest
    }

    /// As wide and high as it is said to be: as its file has it, or as it
    /// is here.
    pub fn sides(&self) -> [usize; 2] {
        match self.size {
            Some(size) => size.map(|side| side as usize),
            None => self.pixels.largest().resolution(),
        }
    }

    /// What it is and how large, and that there is more to its file or less:
    /// "1920 × 1080 PNG", "MP4 video", "64 × 64 GIF, first frame", "640 ×
    /// 480 JPEG, cut short".
    pub fn facts(&self) -> String {
        let name = self.kind.name;
        let is = match self.size {
            Some([w, h]) => format!("{w} × {h} {name}"),
            None => name.to_string(),
        };
        let part = match self.more {
            Some(More::Moves) => ", first frame",
            Some(More::Several) => ", first picture",
            // Nearly every icon has some, and nobody looks for the others.
            Some(More::Sizes) | None => "",
        };
        let short = if self.cut_short { ", cut short" } else { "" };
        format!("{is}{part}{short}")
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
