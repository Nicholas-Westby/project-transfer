//! Showing one file of a transfer's preview or of a project's page: each
//! computer's copy as a text or a picture, held against the other when both
//! have it.

mod ask;
pub mod differences;
mod local;
pub mod media;
mod pairs;
pub mod rows;
pub mod text;
mod waited;
pub mod within;

use crate::net::FilePart;
use crate::pictures::{self, Compared};
pub use ask::{Copies, FileAsk, Opener};
use differences::{Difference, differences};
pub use local::{look, look_at, part_of, read_local};
pub use media::{Alike, Body, Got};
use rows::{Row, align};
use std::sync::Arc;
use std::time::{Duration, Instant};
use text::Text;
pub use waited::while_awaited;
use within::{Stretch, Words, stretches};

/// How long lining two copies up may take before it settles for a rougher
/// match, and finding what differs within their lines after that.
const ALIGN_BUDGET: Duration = Duration::from_secs(2);
const WITHIN_BUDGET: Duration = Duration::from_millis(500);
/// How long finding what differs between two pictures may take before they
/// show without it.
const PICTURES_BUDGET: Duration = Duration::from_secs(4);

/// A file of the open preview or of a project's page, as the viewer shows
/// it.
#[derive(Clone, Debug, PartialEq)]
pub struct FileView {
    pub ask: FileAsk,
    /// Which opening this is; a read fills only the viewer it was for.
    pub opened: u64,
    /// None while the copies are read. Shared, so the window's copy of
    /// the state each frame doesn't copy the file.
    pub shown: Option<Arc<Shown>>,
}

/// One copy, ready to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Pane {
    pub size: u64,
    pub mtime_ms: i64,
    /// Only the start of a text was read.
    pub cut: bool,
    /// Bytes read from the start.
    pub shown: u64,
    pub body: Body,
}

/// Both copies of a file, ready to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// This computer's copy, or why it can't be shown; None when the file
    /// is only on the other computer.
    pub here: Option<Result<Pane, String>>,
    pub there: Option<Result<Pane, String>>,
    /// The two copies lined up; empty unless both are text.
    pub rows: Vec<Row>,
    /// For each row, what differs within its two lines. Empty for one that
    /// is the same, or whose lines have too little in common to say.
    pub within: Vec<Box<[Stretch]>>,
    /// What there is to go through, in order.
    pub differences: Vec<Difference>,
    /// Some of these are past where a line is cut that has one row.
    pub past_cut: bool,
    /// Set when both copies are text and every row matches, or when neither
    /// is and their files are the same.
    pub alike: Option<Alike>,
    /// What differs between two pictures. None also for two that took too
    /// long to compare.
    pub compared: Option<Compared>,
    /// Only the copy here so far; the other computer's is still read.
    pub waiting: bool,
}

impl Shown {
    /// Two copies of which no more is read than this: a picture shows only
    /// where all of its file is here.
    pub fn build(
        here: Option<Result<FilePart, String>>,
        there: Option<Result<FilePart, String>>,
    ) -> Shown {
        let got = |part: Option<Result<FilePart, String>>| part.map(|r| r.map(Got::of));
        Shown::of(got(here), got(there))
    }

    /// Holds two copies against each other, which can take a moment for
    /// large ones: call it off the UI thread.
    pub fn of(here: Option<Result<Got, String>>, there: Option<Result<Got, String>>) -> Shown {
        // What matching lines would still differ in, while the bytes are
        // at hand.
        let alike = match (&here, &there) {
            (Some(Ok(a)), Some(Ok(b))) => a.alike(b),
            _ => None,
        };
        let here = here.map(|r| r.map(|got| got.pane));
        let there = there.map(|r| r.map(|got| got.pane));
        let bodies = match (&here, &there) {
            (Some(Ok(a)), Some(Ok(b))) => Some(((&a.body, a.cut), (&b.body, b.cut))),
            _ => None,
        };
        let texts = match bodies {
            Some(((Body::Text(a), cut_a), (Body::Text(b), cut_b))) => {
                Some([(a, cut_a), (b, cut_b)])
            }
            _ => None,
        };
        let compared = match bodies {
            Some(((Body::Picture(a), _), (Body::Picture(b), _))) => {
                pictures::compare(a, b, Instant::now() + PICTURES_BUDGET)
            }
            _ => None,
        };
        let (rows, within) = texts.map_or_else(Default::default, |[a, b]| compare(a, b));
        let differences = differences(&rows, &within);
        let past_cut = texts.is_some_and(|[(a, _), (b, _)]| {
            let past = |d: &Difference| d.is_past_cut([a, b], &rows, &within);
            differences.iter().any(past)
        });
        let alike = alike.filter(|_| differences.is_empty());
        Shown {
            here,
            there,
            rows,
            within,
            differences,
            past_cut,
            alike,
            compared,
            waiting: false,
        }
    }

    /// Two texts that are no files, such as versions of a note, which is
    /// short enough to do in the frame that asks for it.
    pub fn of_texts(left: &str, right: &str) -> Shown {
        let whole = |text: &str| {
            Some(Ok(FilePart {
                size: text.len() as u64,
                mtime_ms: 0,
                bytes: text.into(),
            }))
        };
        Shown::build(whole(left), whole(right))
    }

    /// Whether only the start of a copy was read, so that more may differ
    /// than shows.
    pub fn cut(&self) -> bool {
        let copies = [&self.here, &self.there].into_iter().flatten().flatten();
        copies.into_iter().any(|p| p.cut)
    }
}

/// Lines two texts up, and finds what differs within the lines that face
/// each other. Each is (lines, cut).
fn compare(left: (&Text, bool), right: (&Text, bool)) -> (Vec<Row>, Vec<Box<[Stretch]>>) {
    let mut words = Words::default();
    let (a, b) = (left.0.lines(), right.0.lines());
    let mut rows = align(&a, &b, &mut words, Instant::now() + ALIGN_BUDGET);
    settle_cut_end(&mut rows, left, right);
    let by = Instant::now() + WITHIN_BUDGET;
    let within = rows.iter().map(|r| match (r.left, r.right) {
        (Some(l), Some(r2)) if r.differs => stretches(a[l], b[r2], &mut words, by),
        _ => Box::default(),
    });
    let within = within.collect();
    (rows, within)
}

/// Past where a cut copy stops, rows at the end aren't known to differ: a
/// line of the other copy may sit in the part not read, and the cut copy's
/// last line may go on into the line it faces. A row that already differs
/// in what was read stays marked. `left` and `right` are (lines, cut).
fn settle_cut_end(rows: &mut [Row], left: (&Text, bool), right: (&Text, bool)) {
    for r in rows.iter_mut().rev() {
        let unknown = match (r.left, r.right) {
            (Some(_), None) => right.1,
            (None, Some(_)) => left.1,
            (Some(a), Some(b)) => {
                goes_on_into(left, a, right.0.line(b)) || goes_on_into(right, b, left.0.line(a))
            }
            (None, None) => false,
        };
        if !unknown {
            break;
        }
        r.differs = false;
    }
}

/// Whether line `n` is a cut copy's last and, as far as it was read, the
/// start of `other`. A `\r` the read ended on may be half a line break.
fn goes_on_into((text, cut): (&Text, bool), n: usize, other: &str) -> bool {
    if !cut || n + 1 != text.len() || text.ends_with_break() {
        return false;
    }
    let line = text.line(n);
    // A trailing CR either belongs to the line or ends it with the next LF.
    other.starts_with(line) || line.strip_suffix('\r') == Some(other)
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
