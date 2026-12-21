//! The Compare project grant discloses relative paths and fingerprints.
//! No path from the other computer is opened here.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The most an inventory's paths may come to, as JSON writes them: a
/// message carries 64 MiB, and each entry adds a fingerprint to its path.
pub(super) const MAX_BYTES: usize = 30 * 1024 * 1024;
/// A fingerprint and the signs JSON puts around an entry.
pub(super) const ENTRY_BYTES: usize = 80;

/// Why one computer's copy can't be compared. It names no path and no
/// place, so the computer that asked is told as well, where whatever else
/// goes wrong with a scan is put in general words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Unfit {
    #[error("too many paths")]
    TooManyPaths,
    #[error("two folders with names that read the same")]
    FolderNames,
    #[error("the ignore rules changed")]
    RulesChanged,
    #[error("a file is open in another program")]
    InUse,
    #[error("a name that Windows programs can't open")]
    Name,
}

impl Unfit {
    /// What to tell whoever asked: of the copy on the computer they are at
    /// (`here`), or of the one on the other computer.
    pub fn said(self, here: bool) -> String {
        let (whose, place) = match here {
            true => ("This computer's", "here"),
            false => ("The other computer's", "there"),
        };
        match self {
            Self::TooManyPaths => format!(
                "{whose} copy has too many paths to compare. Narrow the project with ignore \
                 rules {place}, then compare again."
            ),
            Self::FolderNames => format!(
                "{whose} copy has two folders whose names read the same. Give them distinct \
                 names {place}, then compare again."
            ),
            Self::RulesChanged => {
                format!("{whose} ignore rules changed during the comparison. Compare again.")
            }
            Self::InUse => format!(
                "A file in {} copy is open in another program, which keeps it from being \
                 read. Close it {place}, then try again.",
                whose.to_lowercase()
            ),
            Self::Name => format!(
                "A file in {} copy has a name that ends with a dot or a space, which \
                 Windows programs can't open. Rename or remove it {place}, then try again.",
                whose.to_lowercase()
            ),
        }
    }

    /// `e`, from a scan, as this reason where the scan met such a name.
    /// The scan's own words stay under it: they name the file, which only
    /// its own computer is told.
    pub(super) fn named(e: anyhow::Error) -> anyhow::Error {
        match e.downcast_ref::<crate::manifest::Unopenable>() {
            Some(_) => e.context(Self::Name),
            None => e,
        }
    }

    /// `e`, from reading a file, as this reason where another program holds
    /// the file: on Windows (`windows`) a sharing or lock violation, which
    /// is how an open document, database or mailbox answers there and which
    /// has no kind of its own.
    ///
    /// `rel` is the file, which stays under the reason as a scan's own
    /// words do: only its own computer is told which file to close.
    pub(super) fn held(e: std::io::Error, windows: bool, rel: &str) -> anyhow::Error {
        const SHARING_VIOLATION: i32 = 32;
        const LOCK_VIOLATION: i32 = 33;
        let locked = matches!(e.raw_os_error(), Some(SHARING_VIOLATION | LOCK_VIOLATION));
        match e.kind() == std::io::ErrorKind::ResourceBusy || (windows && locked) {
            true => anyhow::Error::new(Held(rel.to_owned())).context(Self::InUse),
            false => anyhow::Error::new(e).context(format!("could not read `{rel}`")),
        }
    }
}

/// The file another program holds, by its path in its folder.
#[derive(Debug, thiserror::Error)]
#[error("`{0}` is open in another program")]
pub struct Held(pub String);

/// How many bytes JSON writes `text` in, its quotes aside. A name made of
/// control characters takes six times its length, which a count of the
/// name's own bytes would let past the limit of a message.
pub(super) fn json_len(text: &str) -> usize {
    let one = |b: u8| match b {
        b'"' | b'\\' | 0x08 | b'\t' | b'\n' | 0x0C | b'\r' => 2,
        0..=0x1F => 6,
        _ => 1,
    };
    text.bytes().map(one).sum()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Inventory {
    description: String,
    // Match the same folder names as Transfer status does, but retain
    // the original spelling on each computer for the result.
    folders: BTreeMap<String, Folder>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub(super) struct Folder {
    name: String,
    entries: BTreeMap<String, String>,
}

impl Inventory {
    pub(super) fn new(text: &str) -> Self {
        Self {
            description: blake3::hash(text.as_bytes()).to_hex().to_string(),
            folders: BTreeMap::new(),
        }
    }

    pub(super) fn folder(&mut self, label: &str) -> Result<&mut Folder, Unfit> {
        use std::collections::btree_map::Entry;
        let name = crate::plain::name(label);
        match self.folders.entry(name.to_lowercase()) {
            Entry::Vacant(free) if !name.is_empty() => Ok(free.insert(Folder {
                name,
                // Include the folder itself, even when empty.
                entries: BTreeMap::from([(String::new(), String::new())]),
            })),
            _ => Err(Unfit::FolderNames),
        }
    }

    pub(crate) fn compare(&self, here: Option<&Self>) -> Differences {
        let mut result = Differences {
            missing: here.is_none(),
            description: here.is_none_or(|h| h.description != self.description),
            ..Default::default()
        };
        if let Some(here) = here {
            for (key, folder) in &here.folders {
                let other = self.folders.get(key);
                for (path, hash) in &folder.entries {
                    match other.and_then(|f| f.entries.get(path)) {
                        None => result.here.add(&folder.name, path),
                        Some(value) if value != hash => result.different.add(&folder.name, path),
                        _ => {}
                    }
                }
            }
        }
        for (key, folder) in &self.folders {
            let local = here.and_then(|h| h.folders.get(key));
            for path in folder.entries.keys() {
                if local.is_none_or(|f| !f.entries.contains_key(path)) {
                    result.there.add(&folder.name, path);
                }
            }
        }
        result
    }
}

impl Folder {
    pub(super) fn add(&mut self, path: String, fingerprint: String) {
        self.entries.insert(path, fingerprint);
    }
}

#[derive(Default)]
pub(crate) struct Differences {
    pub missing: bool,
    pub description: bool,
    pub here: Paths,
    pub there: Paths,
    pub different: Paths,
}

#[derive(Default)]
pub(crate) struct Paths {
    pub count: usize,
    pub listed: Vec<String>,
}

impl Paths {
    fn add(&mut self, folder: &str, path: &str) {
        self.count += 1;
        // The peer controls both strings. Bound the size of the displayed
        // result as well as its line count, and report any truncation.
        if self.count <= 200 && folder.len() + path.len() <= 8192 {
            self.listed.push(format!("{folder}/{path}"));
        }
    }
}

#[cfg(test)]
#[path = "inventory_tests.rs"]
mod tests;
