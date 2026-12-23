//! How a computer shows another that it has one of its projects too.
//!
//! Every paired computer hears which projects are here, so a project's own
//! id shows nothing, and a computer may list one it doesn't have. A
//! folder's id is random and known where the project is. It never travels
//! as the sign itself, or the computer that is asked could send it back as
//! its own: what travels is a hash of it that is of use only from the one
//! computer to the other.

use crate::identity::{hex, unhex};
use crate::model::{FolderId, Project, ProjectId};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;

/// Travels as its 64 hex digits, and nothing else is read as one.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(try_from = "String", into = "String")]
pub struct Sign([u8; 32]);

impl From<Sign> for String {
    fn from(sign: Sign) -> String {
        hex(&sign.0)
    }
}

impl TryFrom<String> for Sign {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Sign, Self::Error> {
        let bytes = unhex(&text, 32).and_then(|b| b.try_into().ok());
        bytes.map(Sign).ok_or("not a sign of a folder")
    }
}

/// A project the asking computer has, by a sign for each of its folders
/// there.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Held {
    pub project: ProjectId,
    pub folders: Vec<Sign>,
}

/// The two computers, each by the fingerprint of the keys it proves to
/// hold when they connect. An id won't do: a computer can say any.
#[derive(Clone, Copy, Debug)]
pub struct Between<'a> {
    pub asker: &'a str,
    pub asked: &'a str,
}

impl Between<'_> {
    fn sign(&self, folder: FolderId) -> Sign {
        let mut hash = Sha256::new();
        let parts = [
            b"project-transfer: has the project of this folder",
            folder.as_bytes().as_slice(),
            self.asker.as_bytes(),
            self.asked.as_bytes(),
        ];
        for part in parts {
            // Its length first, so that no part runs on into the next.
            hash.update((part.len() as u64).to_be_bytes());
            hash.update(part);
        }
        Sign(hash.finalize().into())
    }
}

impl Held {
    pub fn show(p: &Project, between: Between) -> Held {
        Held {
            project: p.id,
            folders: p.folders.iter().map(|f| between.sign(f.id)).collect(),
        }
    }
}

/// Those of `projects` that the asking computer has too, as what it `held`
/// shows.
pub fn both_have(projects: &[Project], held: &[Held], between: Between) -> Vec<ProjectId> {
    let shown = |p: &&Project| {
        let theirs = held.iter().filter(|h| h.project == p.id);
        let mut signs = theirs.flat_map(|h| &h.folders).peekable();
        if signs.peek().is_none() {
            return false;
        }
        // Made once, and only then looked at theirs: how many come is the
        // other computer's to say, so a wrong one must cost no hash.
        let ours: HashSet<Sign> = p.folders.iter().map(|f| between.sign(f.id)).collect();
        signs.any(|s| ours.contains(s))
    };
    projects.iter().filter(shown).map(|p| p.id).collect()
}

#[cfg(test)]
#[path = "held_tests.rs"]
mod tests;
