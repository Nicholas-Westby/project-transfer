//! A chain as a person looks it over before it runs: every command with
//! the text it has now, at each place it stands. What they looked over is
//! what runs, so it goes by a hash of all of it.

use super::{Chain, member};
use crate::input_types::TypedInput;
use crate::model::{Command, Os, Project};
use serde::{Deserialize, Serialize};

/// A command of a chain, as whoever looks the chain over reads it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shown {
    pub label: String,
    pub line: String,
    #[serde(default)]
    pub description: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub input_types: Vec<TypedInput>,
    pub created_on: Os,
}

/// A chain as a paired computer that may run it gets it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outline {
    /// Changes with anything in `chain`. A run names it, so that the
    /// computer that runs the chain knows which one its asker saw.
    pub stamp: String,
    pub chain: Chain<Shown>,
}

impl Shown {
    pub fn of(c: &Command) -> Shown {
        Shown {
            label: c.label.clone(),
            line: c.line.clone(),
            description: c.description.clone(),
            input_types: c.input_types.clone(),
            created_on: c.created_on,
        }
    }
}

impl Chain {
    /// The chain with each command as `p` has it now, or why it can't run.
    pub fn filled(&self, p: &Project) -> Result<Chain<Command>, String> {
        self.check(p)?;
        self.map(|_, id| member(p, *id).cloned().ok_or_else(String::new))
    }

    pub fn outline(&self, p: &Project) -> Result<Outline, String> {
        let chain = self.filled(p)?.shown();
        Ok(Outline {
            // Two commands can look identical but have separate ids and
            // take separate turns. Bind the review to the selected ones.
            stamp: hash(&(self, &chain)),
            chain,
        })
    }

    /// Only the host sees private scripts, so the stamp is of what the
    /// other computer reads: with the rest of the outline in hand, it could
    /// test a guess at a hidden script against a hash of the script. With
    /// nothing hidden this is `outline`, stamp and all.
    pub(crate) fn remote_outline(&self, p: &Project) -> Result<Outline, String> {
        let mut outline = self.outline(p)?;
        outline.chain = self.map(|_, id| {
            let c = member(p, *id).ok_or_else(String::new)?;
            let mut step = Shown::of(c);
            step.line = crate::remote_commands::public_line(c);
            Ok::<_, String>(step)
        })?;
        outline.stamp = hash(&(self, &outline.chain));
        Ok(outline)
    }

    /// What a run on this computer is held to: the chain as its user saw
    /// it, and the folder it runs in.
    pub fn review(&self, p: &Project) -> Result<String, String> {
        let stamp = self.outline(p)?.stamp;
        let root = p
            .folders
            .iter()
            .find(|f| f.id == p.primary)
            .and_then(|f| f.local_path.as_ref())
            .ok_or("Set the primary folder before running this chain.")?;
        // As bytes: a path need not be text.
        let root = root.as_os_str().as_encoded_bytes();
        Ok(hash(&(p.id, p.primary, root, stamp)))
    }
}

impl Chain<Command> {
    pub fn shown(&self) -> Chain<Shown> {
        let shown = self.map(|_, c| Ok::<_, std::convert::Infallible>(Shown::of(c)));
        shown.unwrap_or_else(|never| match never {})
    }
}

pub(super) fn hash(what: &impl Serialize) -> String {
    let mut hash = blake3::Hasher::new();
    serde_json::to_writer(&mut hash, what).expect("a chain is plain data");
    hash.finalize().to_hex().to_string()
}

#[cfg(test)]
#[path = "review_tests.rs"]
mod tests;
