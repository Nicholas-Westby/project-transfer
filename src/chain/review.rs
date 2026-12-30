//! A chain as a person looks it over before it runs: every command with
//! the text it has now, at each place it stands. What they looked over is
//! what runs, so it goes by a hash of all of it.

use super::{Chain, Found, Ready, Step, member, runs_in, titled};
use crate::input_types::TypedInput;
use crate::model::{Command, Os, Project};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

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
    /// What its project is called, where that isn't the chain's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// The folder of that project, which it runs in. It stays here: no
    /// other computer is told where anything is on this one.
    #[serde(skip)]
    pub folder: Option<PathBuf>,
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
    /// A command of the chain's own project.
    pub fn of(c: &Command) -> Shown {
        Shown {
            label: c.label.clone(),
            line: c.line.clone(),
            description: c.description.clone(),
            input_types: c.input_types.clone(),
            created_on: c.created_on,
            project: None,
            folder: None,
        }
    }

    /// Its name, and its project's where that isn't the chain's own.
    pub fn title(&self) -> String {
        titled(&self.label, self.project.as_deref())
    }
}

impl Found<'_> {
    pub fn shown(&self) -> Shown {
        let folder = runs_in(self.project).filter(|_| self.elsewhere);
        Shown {
            project: self.from().map(String::from),
            folder: folder.map(PathBuf::from),
            ..Shown::of(self.command)
        }
    }
}

impl Chain {
    /// This chain of `p` with each command as it is now, or why it can't
    /// run.
    pub fn filled(&self, all: &[Project], p: &Project) -> Result<Chain<Ready>, String> {
        self.each(all, p, |found| found.ready())
    }

    fn each<D>(
        &self,
        all: &[Project],
        p: &Project,
        f: impl Fn(Found) -> D,
    ) -> Result<Chain<D>, String> {
        self.check(all, p)?;
        self.map(|_, which| member(all, p, *which).map(&f).ok_or_else(String::new))
    }

    pub fn outline(&self, all: &[Project], p: &Project) -> Result<Outline, String> {
        let chain = self.each(all, p, |found| found.shown())?;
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
    /// nothing hidden, and no command of another project, this is
    /// `outline`, stamp and all.
    pub(crate) fn remote_outline(&self, all: &[Project], p: &Project) -> Result<Outline, String> {
        let chain = self.each(all, p, |found| {
            let mut step = found.shown();
            step.line = crate::remote_commands::public_line(found.command);
            // An older version of the app reads past the project's own
            // field, so the name says it too. A newer one takes it off
            // again (`protocol_plain`).
            step.label = step.title();
            step.folder = None;
            step
        })?;
        Ok(Outline {
            stamp: hash(&(self, &chain)),
            chain,
        })
    }

    /// What a run on this computer is held to: the chain as its user saw
    /// it, and the folder that each of its commands runs in.
    pub fn review(&self, all: &[Project], p: &Project) -> Result<String, String> {
        let stamp = self.outline(all, p)?.stamp;
        let folders = self.folders(all, p)?;
        // As bytes: a path need not be text.
        let bytes = |path: &Path| path.as_os_str().as_encoded_bytes().to_vec();
        let each: Vec<_> = folders
            .iter()
            .map(|p| (p.id, p.primary, runs_in(p).map(bytes)))
            .collect();
        Ok(hash(&(each, stamp)))
    }

    /// The projects that this chain of `p` runs commands in: `p`, whose
    /// folder every step gets, and then the others, each once.
    pub fn projects<'a>(&self, all: &'a [Project], p: &'a Project) -> Vec<&'a Project> {
        let mut projects = vec![p];
        for (_, s) in self.numbered() {
            let found = member(all, p, s.command).map(|found| found.project);
            projects.extend(found.filter(|f| !projects.iter().any(|p| p.id == f.id)));
        }
        projects
    }

    /// `projects`, or which of them has no folder here to run in.
    fn folders<'a>(&self, all: &'a [Project], p: &'a Project) -> Result<Vec<&'a Project>, String> {
        if runs_in(p).is_none() {
            return Err("Set the primary folder before running this chain.".into());
        }
        let unplaced = |(_, s): &(String, &Step)| {
            member(all, p, s.command).is_some_and(|found| runs_in(found.project).is_none())
        };
        if let Some((step, s)) = self.numbered().into_iter().find(unplaced) {
            let project = member(all, p, s.command).map(|found| found.project.name.as_str());
            return Err(format!(
                "Step {step} runs in the project {}, whose primary folder has no place on this \
                 computer yet. Choose one before running this chain.",
                project.unwrap_or_default()
            ));
        }
        Ok(self.projects(all, p))
    }
}

impl From<&Ready> for Shown {
    fn from(r: &Ready) -> Shown {
        Shown {
            project: r.from.clone(),
            folder: r.folder.clone().filter(|_| r.from.is_some()),
            ..Shown::of(&r.command)
        }
    }
}

impl Chain<Ready> {
    pub fn shown(&self) -> Chain<Shown> {
        let shown = self.map(|_, r| Ok::<_, std::convert::Infallible>(Shown::from(r)));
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
