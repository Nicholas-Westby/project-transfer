//! Updating an installed copy from GitHub. `cargo xtask install` builds the
//! installed copies; each looks at the version GitHub's `main` has, and on
//! request downloads that source and runs the same installer from it, which
//! closes this copy, swaps the new one in and opens it (`--reopen`). Copies
//! run with `cargo run` never look. The core drives this off the UI thread
//! (`core::update`); this module holds the parts that do the work.

pub mod fetch;
pub mod run;
pub mod setup;
#[cfg(test)]
pub(crate) mod testing;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The branch whose newest version installed copies follow.
const BRANCH: &str = "main";
/// Long enough after the start for the window, discovery and the first
/// polls to have gone first.
const FIRST_CHECK: Duration = Duration::from_secs(5);

/// A version as Cargo.toml writes it: three numbers, compared as numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version(pub u64, pub u64, pub u64);

impl Version {
    pub fn parse(text: &str) -> Option<Version> {
        let mut parts = text.split('.').map(|p| {
            // `parse` alone takes a leading `+`.
            p.bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| p.parse::<u64>().ok())
                .flatten()
        });
        let v = Version(parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(v)
    }

    /// This copy's. The version bump keeps it three numbers; were it not,
    /// every version would count as newer, which only offers an update.
    pub fn this() -> Version {
        Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version(0, 0, 0))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// The version in the `[package]` table of a Cargo.toml, read the way
/// `xtask/src/version.rs` writes it.
pub fn package_version(toml: &str) -> Option<String> {
    let mut in_package = false;
    for line in toml.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_package = t == "[package]";
            continue;
        }
        let Some(rest) = t.strip_prefix("version") else {
            continue;
        };
        let value = rest.trim_start().strip_prefix('=').map(str::trim_start);
        if let Some(quoted) = value.and_then(|v| v.strip_prefix('"'))
            && in_package
        {
            return quoted.split('"').next().map(str::to_owned);
        }
    }
    None
}

/// Where the newest version is said and served.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    /// A Cargo.toml whose `[package]` version is the newest one, sent as
    /// is when asked for as `fetch::RAW`.
    pub manifest: String,
    /// A tar.gz of that version's source, with one folder at the top.
    pub archive: String,
}

impl Source {
    /// GitHub's copy of `branch` of `repository`, a
    /// `https://github.com/<owner>/<name>` address like Cargo.toml's.
    ///
    /// The manifest comes from GitHub's API, which reads the branch as it
    /// is: raw.githubusercontent.com keeps a file for 5 minutes, so a copy
    /// that checked just after a push heard that the version before was
    /// still the newest. The API answers 60 requests an hour from each
    /// network that doesn't sign in, far more than copies make. The archive
    /// is made from the branch as it is too.
    pub fn github(repository: &str, branch: &str) -> Option<Source> {
        let path = repository.strip_prefix("https://github.com/")?;
        let path = path.trim_end_matches('/');
        let path = path.strip_suffix(".git").unwrap_or(path);
        let (owner, name) = path.split_once('/')?;
        if owner.is_empty() || name.is_empty() || name.contains('/') {
            return None;
        }
        Some(Source {
            manifest: format!(
                "https://api.github.com/repos/{owner}/{name}/contents/Cargo.toml?ref={branch}"
            ),
            archive: format!(
                "https://github.com/{owner}/{name}/archive/refs/heads/{branch}.tar.gz"
            ),
        })
    }
}

/// What installs the downloaded source: cargo builds the source's own
/// installer, which then runs on its own, so the app it reopens descends
/// from neither cargo nor rustup.
#[derive(Clone, Debug, PartialEq)]
pub struct Installer {
    pub build: Step,
    pub install: Step,
    /// The PATH both run with; None keeps this copy's.
    pub path: Option<OsString>,
}

/// A program and its arguments, run in the source folder. A relative
/// program of more than one part is found in that folder too.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub program: PathBuf,
    pub args: Vec<OsString>,
}

/// How the core learns what installs an update here.
#[derive(Clone, Debug)]
pub enum Setup {
    /// Looks at this computer, off the UI thread: where this copy is
    /// installed and whether it has what building needs (`setup`).
    ThisComputer,
    /// For tests: this installer, or why there is none.
    Given(Result<Installer, String>),
}

#[derive(Clone, Debug)]
pub struct UpdateOptions {
    pub source: Source,
    /// This copy's version.
    pub version: Version,
    pub setup: Setup,
    /// Where each update's download folder is made.
    pub scratch: PathBuf,
    /// How long after the start to look, or None to look only when asked.
    pub first_check: Option<Duration>,
}

#[derive(Clone, Debug)]
pub enum Updates {
    /// Never looks: copies run from their source folder, and tests.
    Off,
    // Boxed: with Windows' wider paths the options outgrow Off by far.
    On(Box<UpdateOptions>),
}

impl Updates {
    /// What this copy does. `cargo xtask install` builds with
    /// PROJECT_TRANSFER_INSTALLED set, so only installed copies look, and
    /// only at the repository Cargo.toml names.
    pub fn for_this_copy() -> Updates {
        if option_env!("PROJECT_TRANSFER_INSTALLED").is_none() {
            return Updates::Off;
        }
        let Some(source) = Source::github(env!("CARGO_PKG_REPOSITORY"), BRANCH) else {
            return Updates::Off;
        };
        Updates::On(Box::new(UpdateOptions {
            source,
            version: Version::this(),
            setup: Setup::ThisComputer,
            scratch: scratch_root(),
            first_check: Some(FIRST_CHECK),
        }))
    }
}

/// Where download folders go: the temp folder, except that many Linux
/// systems keep /tmp in memory, and a build needs about a gigabyte.
pub fn scratch_root() -> PathBuf {
    pick_scratch(
        cfg!(target_os = "linux"),
        std::env::var_os("TMPDIR").is_some(),
        Path::new("/var/tmp").is_dir(),
        std::env::temp_dir(),
    )
}

fn pick_scratch(linux: bool, tmpdir: bool, var_tmp: bool, temp: PathBuf) -> PathBuf {
    if linux && !tmpdir && var_tmp {
        PathBuf::from("/var/tmp")
    } else {
        temp
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
