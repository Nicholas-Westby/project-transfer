//! The start of a file read as text for the viewer: lines without their
//! endings, or a note that it is not text.

use std::borrow::Cow;
use std::ops::Range;

/// Columns a tab moves to the next multiple of.
pub const TAB: usize = 4;

/// How a copy's lines end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Endings {
    /// One line with no ending.
    None,
    Lf,
    Crlf,
    /// Some lines end one way and some the other.
    Mixed,
}

impl Endings {
    /// For a note such as "CRLF here, LF on Desk".
    pub fn name(self) -> &'static str {
        match self {
            Endings::None => "none",
            Endings::Lf => "LF",
            Endings::Crlf => "CRLF",
            Endings::Mixed => "mixed",
        }
    }
}

/// What starts some texts and shows nothing.
const MARK: char = '\u{feff}';

/// In what two copies with the same lines differ all the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unseen {
    /// Some of their lines end another way.
    pub endings: bool,
    /// Only one starts with a byte-order mark.
    pub mark: bool,
    /// Only one has a line break at its end.
    pub last: bool,
}

impl Unseen {
    pub fn between(a: &[u8], b: &[u8]) -> Unseen {
        let mark = MARK.to_string();
        let mark = |t: &[u8]| t.starts_with(mark.as_bytes());
        let last = |t: &[u8]| t.ends_with(b"\n");
        Unseen {
            endings: windows(a).zip(windows(b)).any(|(a, b)| a != b),
            mark: mark(a) != mark(b),
            last: last(a) != last(b),
        }
    }
}

/// For each line break of `text`, whether it is a CRLF.
fn windows(text: &[u8]) -> impl Iterator<Item = bool> {
    let breaks = (0..text.len()).filter(|i| text[*i] == b'\n');
    breaks.map(|i| i > 0 && text[i - 1] == b'\r')
}

/// A copy's text, split into lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    body: String,
    /// Where each line sits in `body`, without its ending.
    lines: Vec<Range<usize>>,
    pub endings: Endings,
}

impl Text {
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Line `i`, as in the file but without its ending.
    pub fn line(&self, i: usize) -> &str {
        &self.body[self.lines[i].clone()]
    }

    /// Even in a partial read, a line ending means the last line is complete.
    pub(super) fn ends_with_break(&self) -> bool {
        self.body.ends_with('\n')
    }

    /// Every line, for lining two copies up.
    pub fn lines(&self) -> Vec<&str> {
        (0..self.len()).map(|i| self.line(i)).collect()
    }
}

/// What a copy holds, as far as the viewer can tell.
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    Text(Text),
    /// It holds a NUL byte, or bytes that are not UTF-8.
    Binary,
}

/// Reads `bytes`, the start of a file `size` bytes long. A character cut
/// in two where the read stopped is dropped rather than taken for binary.
pub fn decode(bytes: &[u8], size: u64) -> Body {
    if bytes.contains(&0) {
        return Body::Binary;
    }
    let cut = size > bytes.len() as u64;
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t,
        // `error_len` is None only for a sequence the input ends inside.
        Err(e) if cut && e.error_len().is_none() => {
            std::str::from_utf8(&bytes[..e.valid_up_to()]).unwrap_or_default()
        }
        Err(_) => return Body::Binary,
    };
    let text = text.strip_prefix(MARK).unwrap_or(text);
    Body::Text(split(text))
}

fn split(text: &str) -> Text {
    let mut lines = Vec::new();
    let (mut lf, mut crlf) = (false, false);
    let mut start = 0;
    for (i, _) in text.match_indices('\n') {
        let end = if i > start && text.as_bytes()[i - 1] == b'\r' {
            crlf = true;
            i - 1
        } else {
            lf = true;
            i
        };
        lines.push(start..end);
        start = i + 1;
    }
    if start < text.len() {
        lines.push(start..text.len());
    }
    let endings = match (lf, crlf) {
        (false, false) => Endings::None,
        (true, false) => Endings::Lf,
        (false, true) => Endings::Crlf,
        (true, true) => Endings::Mixed,
    };
    Text {
        body: text.to_string(),
        lines,
        endings,
    }
}

/// Characters of a line drawn at most on one row, a multiple of `TAB`. A
/// longer line ends in "…".
pub const LONGEST: usize = 2_000;

/// Where `line` is cut if it has one row, in bytes. None if all of it shows.
pub fn cut_at(line: &str) -> Option<usize> {
    let mut col = 0;
    line.char_indices().find_map(|(i, c)| {
        let cut = col >= LONGEST;
        col = column_after(col, c);
        cut.then_some(i)
    })
}

/// The column after `c`, which is at column `col` of its line.
pub fn column_after(col: usize, c: char) -> usize {
    match c {
        '\t' => col + TAB - col % TAB,
        _ => col + 1,
    }
}

/// `line` with each tab widened to the next multiple of four columns.
pub fn expand_tabs(line: &str) -> Cow<'_, str> {
    if !line.contains('\t') {
        return Cow::Borrowed(line);
    }
    let mut out = String::with_capacity(line.len() + TAB);
    let mut col = 0;
    for c in line.chars() {
        if c == '\t' {
            let n = TAB - col % TAB;
            out.extend(std::iter::repeat_n(' ', n));
            col += n;
        } else {
            out.push(c);
            col += 1;
        }
    }
    Cow::Owned(out)
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
