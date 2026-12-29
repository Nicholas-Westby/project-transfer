//! Showing one file of a transfer's preview: each computer's copy read
//! as text, lined up side by side when both have it.

pub mod differences;
mod pairs;
pub mod rows;
pub mod text;
pub mod within;

use crate::manifest::{Change, Entry, Kind, mtime_ms};
use crate::model::{Direction, FolderId, InstanceId, ProjectId};
use crate::net::FilePart;
use crate::protocol::MAX_PART;
use crate::transfer::{Preview, safe_join};
use differences::{Difference, differences};
use rows::{Row, align};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use text::{Body, Text, Unseen, decode};
use within::{Stretch, Words, stretches};

/// How long lining two copies up may take before it settles for a rougher
/// match, and finding what differs within their lines after that.
const ALIGN_BUDGET: Duration = Duration::from_secs(2);
const WITHIN_BUDGET: Duration = Duration::from_millis(500);

/// Which copies of a file a line of the preview is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copies {
    /// Only this computer has it.
    Here,
    /// Only the other computer has it.
    There,
    /// Both have it, with different content.
    Both,
    /// Both have it with the same content; only the modified time differs.
    SameContent,
}

impl Copies {
    /// Which copies the preview change `c` is about, or None when it is not
    /// about one file on each side: a folder, a link, or an entry another
    /// kind of entry replaces.
    pub fn of(c: &Change, direction: Direction) -> Option<Copies> {
        let (source, dest) = match direction {
            Direction::Push => (Copies::Here, Copies::There),
            Direction::Pull => (Copies::There, Copies::Here),
        };
        let file = |e: &Entry| matches!(e.kind, Kind::File { .. });
        match c {
            Change::Add(e) if file(e) => Some(source),
            Change::Update { entry, .. } if file(entry) => Some(Copies::Both),
            Change::TimestampOnly(e) if file(e) => Some(Copies::SameContent),
            Change::RemoveFile(_) => Some(dest),
            _ => None,
        }
    }

    /// Whether this computer's copy is read.
    pub fn here(self) -> bool {
        self != Copies::There
    }

    /// Whether the other computer's copy is read. Same content needs only
    /// the one here.
    pub fn there(self) -> bool {
        matches!(self, Copies::There | Copies::Both)
    }
}

/// One file of the open preview, to show.
#[derive(Clone, Debug, PartialEq)]
pub struct FileAsk {
    pub peer: InstanceId,
    pub project: ProjectId,
    pub folder: FolderId,
    /// The folder on this computer, as the preview names it.
    pub local_root: PathBuf,
    /// The file's path inside the folder, '/' separated.
    pub rel: String,
    pub copies: Copies,
}

impl FileAsk {
    /// The file at `rel` in folder `folder`, an index into `p.folders`.
    pub fn new(p: &Preview, folder: usize, rel: &str, copies: Copies) -> FileAsk {
        let f = &p.folders[folder];
        let here = match p.request.direction {
            Direction::Push => &f.source_path,
            Direction::Pull => &f.dest_path,
        };
        FileAsk {
            peer: p.request.peer,
            project: p.request.project,
            folder: f.folder,
            local_root: PathBuf::from(here),
            rel: rel.to_string(),
            copies,
        }
    }
}

/// A file of the open preview, as the viewer shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct FileView {
    pub ask: FileAsk,
    /// Which opening this is; a read fills only the viewer it was for.
    pub opened: u64,
    /// None while the copies are read. Shared, so the window's copy of
    /// the state each frame doesn't copy the file.
    pub shown: Option<Arc<Shown>>,
}

/// What two copies whose lines all match still differ in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alike {
    /// Nothing that was read: the same bytes.
    Bytes,
    /// Only what the viewer doesn't show.
    Lines(Unseen),
}

/// One copy, ready to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Pane {
    pub size: u64,
    pub mtime_ms: i64,
    /// Only the start of the file was read.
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
    /// Set when both copies are text and every row matches.
    pub alike: Option<Alike>,
    /// Only the copy here so far; the other computer's is still read.
    pub waiting: bool,
}

impl Shown {
    /// Reads what was fetched as text and lines the copies up, which can
    /// take a moment for a large file: call it off the UI thread.
    pub fn build(
        here: Option<Result<FilePart, String>>,
        there: Option<Result<FilePart, String>>,
    ) -> Shown {
        // What matching lines would still differ in, while the bytes are
        // at hand.
        let kind = match (&here, &there) {
            (Some(Ok(a)), Some(Ok(b))) => match a.bytes == b.bytes {
                true => Alike::Bytes,
                false => Alike::Lines(Unseen::between(&a.bytes, &b.bytes)),
            },
            _ => Alike::Bytes,
        };
        let here = here.map(|r| r.map(pane));
        let there = there.map(|r| r.map(pane));
        let texts = match (&here, &there) {
            (Some(Ok(a)), Some(Ok(b))) => match (&a.body, &b.body) {
                (Body::Text(ta), Body::Text(tb)) => Some([(ta, a.cut), (tb, b.cut)]),
                _ => None,
            },
            _ => None,
        };
        let (rows, within) = texts.map_or_else(Default::default, |[a, b]| compare(a, b));
        let differences = differences(&rows, &within);
        let past_cut = texts.is_some_and(|[(a, _), (b, _)]| {
            let past = |d: &Difference| d.is_past_cut([a, b], &rows, &within);
            differences.iter().any(past)
        });
        let alike = texts.filter(|_| differences.is_empty()).map(|_| kind);
        Shown {
            here,
            there,
            rows,
            within,
            differences,
            past_cut,
            alike,
            waiting: false,
        }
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

fn pane(f: FilePart) -> Pane {
    Pane {
        size: f.size,
        mtime_ms: f.mtime_ms,
        cut: f.size > f.bytes.len() as u64,
        shown: f.bytes.len() as u64,
        body: decode(&f.bytes, f.size),
    }
}

/// Reads the start of this computer's copy of `rel` in the folder at
/// `root`, as the other computer reads its own: never through a link and
/// never outside the folder. Blocks; call it off the UI thread.
pub fn read_local(root: &Path, rel: &str) -> Result<FilePart, String> {
    let gone = || {
        format!(
            "\"{rel}\" is no longer a file here. Cancel the preview and start it again to see \
             what changed."
        )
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
    let unread = |e: std::io::Error| {
        format!("Could not read \"{rel}\" here: {e}. Close this and try again in a moment.")
    };
    let file = std::fs::File::open(&path).map_err(unread)?;
    let meta = file.metadata().map_err(unread)?;
    let mut bytes = Vec::new();
    file.take(MAX_PART)
        .read_to_end(&mut bytes)
        .map_err(unread)?;
    Ok(FilePart {
        size: meta.len(),
        mtime_ms: mtime_ms(&meta),
        bytes,
    })
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
