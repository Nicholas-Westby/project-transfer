//! One copy of a file by what it is: a text, a picture, a picture that a
//! system made of a file this app can't read, such as a video, or a word on
//! what it is and why nothing of it shows.

use super::Pane;
use super::text::{Text, Unseen, decode};
use crate::net::{FilePart, StillPart};
use crate::pictures::{self, Kind, MAX_PIXELS, More, Picture, Sort, Unread, kind, more_in};
use std::sync::Arc;

/// The largest file of a picture that is read whole: here, and from another
/// computer, where it has to travel first.
pub const MOST_HERE: u64 = 128 * 1024 * 1024;
pub const MOST_THERE: u64 = 32 * 1024 * 1024;

/// More pixels to a side than a still from another computer has.
const WIDEST_STILL: u32 = 2_048;

/// What a copy holds, as far as the viewer can tell.
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    Text(Text),
    Picture(Arc<Picture>),
    /// It is no text, and nothing of it shows.
    Unshown(Unshown),
}

/// What a file is, and why nothing of it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unshown {
    /// None where this app has no word for it.
    pub kind: Option<Kind>,
    pub why: Why,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// There is nothing to see in such a file.
    NoPicture,
    /// It makes no sense, or ends too soon.
    Damaged,
    /// It is more than this app reads.
    TooLarge,
    /// This app can't read it, and the system of the computer that has it
    /// makes no picture of it.
    NoStill,
    /// This computer's system may make one, and gets the file only once its
    /// user asks to see it (`pictures::still`).
    Unasked,
    /// The system had no time for it, and may have another time.
    Late,
    /// The computer that has it runs a version that sends no more than the
    /// start of a file.
    Older,
}

/// What two copies whose lines all match still differ in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alike {
    /// Nothing that was read: the same bytes.
    Bytes,
    /// Only what the viewer doesn't show.
    Lines(Unseen),
}

/// One copy as it was read, before it is held against the other.
#[derive(Clone, Debug)]
pub struct Got {
    pub pane: Pane,
    /// What was read of a text, for what its lines don't show.
    bytes: Vec<u8>,
    /// Stands for all of a file that is no text, where all of it was read.
    whole: Option<blake3::Hash>,
    /// What a picture's file has besides, which a still of it doesn't tell.
    more: Option<More>,
}

/// Whether all of a file is worth reading to show it, of which `part` is
/// the start: a picture this app reads, in a file of at most `most` bytes.
pub fn worth_all(part: &FilePart, most: u64) -> bool {
    let cut = part.size > part.bytes.len() as u64;
    let is_picture = || kind::of(&part.bytes).is_some_and(|k| k.sort == Sort::Picture);
    // As one does that starts with "BM", which is how a bitmap starts.
    let is_text = || decode(&part.bytes, part.size).is_some();
    let fits = || pictures::sides_in(&part.bytes).is_none_or(pictures::fits);
    cut && part.size <= most && is_picture() && !is_text() && fits()
}

impl Got {
    /// What shows of a copy by `part`, where there is nothing more to come.
    /// A large picture takes a moment: call it off the UI thread.
    pub fn of(part: FilePart) -> Got {
        Got::within(part, MAX_PIXELS)
    }

    /// The same, where a picture with more than `most` pixels is too large.
    pub fn within(part: FilePart, most: u64) -> Got {
        Got::read(part, most, &|| true)
    }

    /// The same as `of`, and no picture is read that isn't `wanted` any more
    /// once its turn comes.
    pub fn of_wanted(part: FilePart, wanted: &dyn Fn() -> bool) -> Got {
        Got::read(part, MAX_PIXELS, wanted)
    }

    fn read(part: FilePart, most: u64, wanted: &dyn Fn() -> bool) -> Got {
        let read = part.bytes.len() as u64;
        let cut = part.size > read;
        let mut pane = Pane {
            size: part.size,
            mtime_ms: part.mtime_ms,
            cut,
            shown: read,
            body: match decode(&part.bytes, part.size) {
                Some(text) => Body::Text(text),
                None => seen(&part.bytes, cut, most, wanted),
            },
        };
        if let Body::Text(_) = pane.body {
            let bytes = part.bytes;
            return Got {
                pane,
                bytes,
                whole: None,
                more: None,
            };
        }
        pane.cut = false;
        Got {
            pane,
            // They are of no use once a picture was read, and can be many.
            bytes: Vec::new(),
            whole: (!cut).then(|| blake3::hash(&part.bytes)),
            more: more_in(&part.bytes),
        }
    }

    /// What its file is, if nothing of it shows and a still of it could.
    pub fn lacks_still(&self) -> Option<Kind> {
        match self.pane.body {
            Body::Unshown(Unshown { kind, why }) => match why {
                Why::TooLarge | Why::NoStill | Why::Unasked | Why::Late => kind,
                Why::NoPicture | Why::Damaged | Why::Older => None,
            },
            _ => None,
        }
    }

    /// It lacks one so far, and `why`.
    pub(super) fn lacking(mut self, why: Why) -> Got {
        if let Body::Unshown(what) = &mut self.pane.body {
            what.why = why;
        }
        self
    }

    /// With `still` in place of what it lacks.
    pub fn with(mut self, still: Option<Picture>) -> Got {
        if let Some(mut still) = still {
            still.more = self.more;
            self.pane.body = Body::Picture(Arc::new(still));
        }
        self
    }

    /// Read from a computer whose version can send no still, nor more than
    /// the start of a file.
    pub fn from_older(mut self) -> Got {
        if let Some(kind) = self.lacks_still() {
            self.pane.body = Body::Unshown(Unshown {
                kind: Some(kind),
                why: Why::Older,
            });
        }
        self
    }

    /// What it and `other` still differ in if no line of theirs does, or
    /// that two files that are no texts are the same.
    pub(super) fn alike(&self, other: &Got) -> Option<Alike> {
        match (&self.pane.body, &other.pane.body) {
            (Body::Text(_), Body::Text(_)) if self.bytes == other.bytes => Some(Alike::Bytes),
            (Body::Text(_), Body::Text(_)) => {
                Some(Alike::Lines(Unseen::between(&self.bytes, &other.bytes)))
            }
            (Body::Text(_), _) | (_, Body::Text(_)) => None,
            _ => (self.whole.is_some() && self.whole == other.whole).then_some(Alike::Bytes),
        }
    }
}

/// The picture that another computer sent of its file of `kind`. None if it
/// is no PNG, or larger than any that computer would send.
pub fn still_from(sent: StillPart, kind: Kind) -> Option<Picture> {
    // Or that computer could pick which decoder reads it.
    if kind::of(&sent.png) != Some(kind::PNG) {
        return None;
    }
    let sides = pictures::sides_in(&sent.png)?;
    if sides.iter().any(|side| *side > WIDEST_STILL) {
        return None;
    }
    let read = Picture::read(&sent.png).ok()?;
    let said = sent.sides.filter(|said| can_be_of(sides, *said));
    let mut still = read.of(kind).sized(said);
    still.cut_short = sent.cut_short;
    Some(still)
}

/// Whether a still with the sides `still` can be of a picture with the sides
/// `said`: one no smaller than its still and with the same proportions. It
/// may have more pixels than this app takes on, as a system makes stills of
/// those too.
fn can_be_of(still: [u32; 2], said: [u32; 2]) -> bool {
    let ([w, h], [wide, high]) = (still.map(u64::from), said.map(u64::from));
    // It was made smaller up to twice, and each side rounded each time.
    let off = (w * high).abs_diff(h * wide);
    w <= wide && h <= high && off <= 2 * (wide + high)
}

/// What `bytes` show, which are no text and all of a file unless it is
/// `cut`. A picture with more than `most` pixels doesn't, nor one that
/// isn't `wanted` any more.
fn seen(bytes: &[u8], cut: bool, most: u64, wanted: &dyn Fn() -> bool) -> Body {
    let kind = kind::of(bytes);
    let unshown = |why| Body::Unshown(Unshown { kind, why });
    let more = || pictures::sides_in(bytes).is_some_and(|sides| pictures::pixels(sides) > most);
    match kind.map(|k| k.sort) {
        None | Some(Sort::Other) => unshown(Why::NoPicture),
        Some(Sort::Foreign | Sort::Video | Sort::Document) => unshown(Why::NoStill),
        Some(Sort::Picture) if cut || more() => unshown(Why::TooLarge),
        Some(Sort::Picture) => match Picture::read_for(bytes, wanted) {
            Ok(picture) => Body::Picture(Arc::new(picture)),
            Err(Unread::Unwanted) => unshown(Why::Late),
            Err(Unread::NotOne) => unshown(Why::NoStill),
            Err(Unread::TooLarge) => unshown(Why::TooLarge),
            Err(Unread::Damaged) => unshown(Why::Damaged),
        },
    }
}

#[cfg(test)]
#[path = "media_tests.rs"]
mod tests;
