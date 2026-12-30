//! What shows of a file that goes with a run: the start of a text, or a
//! small picture. It is enough to tell what the file is, for whoever sends
//! it, lets the run start or looks back at it.

use crate::net::FilePart;
use crate::pictures::Picture;
use crate::pictures::still::Ask;
use crate::viewer::look_at;
use crate::viewer::media::{Body, Got, Unshown, Why};
use std::fmt;
use std::fs::Metadata;
use std::path::Path;
use std::sync::Arc;

/// As much of a file as shows.
#[derive(Clone, Copy, Debug)]
pub struct Most {
    /// Bytes and lines of a text.
    text: usize,
    lines: usize,
    /// Pixels of the longest side of a picture.
    picture: usize,
}

/// In a sheet: more than a person reads there, and no more than the window
/// lays out at once. A picture is as wide as the sheet on a dense screen.
pub const IN_A_SHEET: Most = Most {
    text: 128 * 1024,
    lines: 3_000,
    picture: 1_024,
};
/// In the history, which keeps those of many runs.
pub const IN_THE_HISTORY: Most = Most {
    text: 64 * 1024,
    lines: 1_500,
    picture: 512,
};

/// What shows of one file.
#[derive(Clone, PartialEq)]
pub struct Preview {
    /// The bytes of its file.
    pub size: u64,
    pub look: Look,
}

#[derive(Clone, PartialEq)]
pub enum Look {
    Text(Excerpt),
    Picture(Arc<Picture>),
    /// It is neither, or can't be read as what it is.
    Nothing(Unshown),
    /// A cloud folder has it elsewhere: reading it would fetch all of it.
    Online,
    /// The disk wouldn't give it, which said this.
    Failed(String),
}

/// The start of a text, or all of it.
#[derive(Clone, PartialEq)]
pub struct Excerpt {
    /// Its lines with a line feed between them, however they end in the
    /// file.
    pub text: String,
    /// How many lines the whole text has, where that is known.
    pub lines: Option<usize>,
    /// There is more in the file.
    pub cut: bool,
}

impl Excerpt {
    /// As many of `lines` as there is room for. The file has more than those
    /// if it was `cut`, and so many in all, where that is known.
    fn of<'a>(
        lines: impl IntoIterator<Item = &'a str>,
        in_all: Option<usize>,
        cut: bool,
        most: Most,
    ) -> Excerpt {
        let mut text = String::new();
        let mut cut = cut;
        for (n, line) in lines.into_iter().enumerate() {
            let room = most.text.saturating_sub(text.len() + 1);
            if n >= most.lines || room == 0 {
                cut = true;
                break;
            }
            if n > 0 {
                text.push('\n');
            }
            text.push_str(&line[..line.floor_char_boundary(room)]);
            if line.len() > room {
                cut = true;
                break;
            }
        }
        Excerpt {
            text,
            lines: in_all,
            cut,
        }
    }
}

impl Preview {
    /// Reads the file at `path`, with the help of the system where that gets
    /// it for who asks. It takes a moment, so not on the window's thread.
    pub fn of_file(path: &Path, ask: Ask) -> Preview {
        let failed = |e: std::io::Error| Preview {
            size: 0,
            look: Look::Failed(e.to_string()),
        };
        let meta = match std::fs::metadata(path) {
            Ok(meta) => meta,
            Err(e) => return failed(e),
        };
        if !meta.is_file() {
            return failed(std::io::Error::other("it isn't a file"));
        }
        if online(&meta) {
            return Preview {
                size: meta.len(),
                look: Look::Online,
            };
        }
        match look_at(path, ask) {
            Ok(got) => Preview::of(got, IN_A_SHEET),
            Err(e) => failed(e),
        }
    }

    /// By the first bytes of a file, or all of them, without the help of the
    /// system: what this app reads itself, and of pictures those with no
    /// more than `most` pixels.
    pub fn of_part(part: FilePart, most: u64) -> Preview {
        Preview::of(Got::within(part, most), IN_THE_HISTORY)
    }

    fn of(got: Got, most: Most) -> Preview {
        let pane = got.pane;
        let look = match pane.body {
            Body::Text(text) => {
                let in_all = (!pane.cut).then_some(text.len());
                Look::Text(Excerpt::of(text.lines(), in_all, pane.cut, most))
            }
            Body::Picture(picture) => Look::Picture(within(picture, most)),
            Body::Unshown(what) => Look::Nothing(what),
        };
        Preview {
            size: pane.size,
            look,
        }
    }

    /// The same for the history. None of what shows nothing is lost there:
    /// it says as much without.
    pub fn for_history(&self) -> Preview {
        let most = IN_THE_HISTORY;
        let look = match &self.look {
            Look::Text(e) => Look::Text(Excerpt::of(e.text.split('\n'), e.lines, e.cut, most)),
            Look::Picture(p) => Look::Picture(within(p.clone(), most)),
            other => other.clone(),
        };
        let kept = Preview {
            size: self.size,
            look,
        };
        kept.settled()
    }

    /// The same where nobody asks for its still any more.
    pub fn settled(mut self) -> Preview {
        if let Look::Nothing(what) = &mut self.look
            && matches!(what.why, Why::Unasked | Why::Late)
        {
            what.why = Why::NoStill;
        }
        self
    }

    /// Whether more of it may show with the help of the system that has its
    /// file, or once all of it is read.
    pub fn lacks_still(&self) -> bool {
        let still = [Why::NoStill, Why::TooLarge, Why::Unasked, Why::Late];
        self.why().is_some_and(|why| still.contains(&why))
    }

    /// Why nothing of it shows, though its file could be read.
    pub fn why(&self) -> Option<Why> {
        match &self.look {
            Look::Nothing(what) => Some(what.why),
            _ => None,
        }
    }

    /// Whether its file couldn't be read.
    pub fn failed(&self) -> bool {
        matches!(self.look, Look::Failed(_))
    }

    /// The memory it takes, about.
    pub fn bytes(&self) -> usize {
        size_of::<Preview>()
            + match &self.look {
                Look::Text(e) => e.text.len(),
                Look::Picture(p) => p.pixels.bytes(),
                Look::Failed(why) => why.len(),
                Look::Nothing(_) | Look::Online => 0,
            }
    }
}

fn within(picture: Arc<Picture>, most: Most) -> Arc<Picture> {
    match picture.within(most.picture) {
        Some(smaller) => Arc::new(smaller),
        None => picture,
    }
}

/// Whether reading the file would fetch it first, as with one that a cloud
/// folder shows here and keeps elsewhere.
pub fn online(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
            FILE_ATTRIBUTE_RECALL_ON_OPEN,
        };
        let elsewhere = FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
            | FILE_ATTRIBUTE_RECALL_ON_OPEN;
        meta.file_attributes() & elsewhere != 0
    }
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt as _;
        // SF_DATALESS in <sys/stat.h>.
        meta.st_flags() & 0x4000_0000 != 0
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = meta;
        false
    }
}

/// `bytes` in a file at `path` that says it is kept elsewhere.
#[cfg(all(test, windows))]
pub(crate) fn kept_online(path: std::path::PathBuf, bytes: &[u8]) -> std::path::PathBuf {
    use std::io::Write as _;
    use std::os::windows::fs::OpenOptionsExt as _;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_OFFLINE;
    let mut new = std::fs::OpenOptions::new();
    new.write(true).create_new(true);
    let file = new.attributes(FILE_ATTRIBUTE_OFFLINE).open(&path);
    file.unwrap().write_all(bytes).unwrap();
    path
}

/// It is what a file holds, which has no place in a log.
impl fmt::Debug for Preview {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a preview")
    }
}

#[cfg(test)]
#[path = "preview_tests.rs"]
mod tests;
