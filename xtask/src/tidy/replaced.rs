//! Clears the builds that can never be used again, as cargo's records show,
//! and keeps the others, so that nothing has to be compiled a second time.
//!
//! The current build of a target, made in a given way, is the newest one that
//! needs only crates the manifests declare today. The newest of all may be a
//! try with a crate since taken out. An older one is replaced when it was made
//! with other dependencies, for another version of the project or from a
//! replaced build of its library. Age alone replaces nothing: cargo builds a
//! dependency one way for `--workspace` and another for one package, so two
//! builds that differ only in that are both in use.

use super::records::{self, Build};
use super::workspace::Workspace;
use super::{PACKAGE, folders_in, older_cargo};
use anyhow::Result;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

#[derive(Debug, Default, PartialEq)]
pub(super) struct Cleared {
    pub builds: usize,
    pub incremental: usize,
}

/// Clears `folder`, such as target/debug. When it isn't the project's `own`,
/// another workspace may have builds in it with the names of all but the app.
/// `xtask` is the program that runs this.
pub(super) fn clear(
    folder: &Path,
    workspace: &Workspace,
    own: bool,
    xtask: Option<&Path>,
) -> Result<Cleared> {
    let app = [PACKAGE.to_string()];
    let packages = if own { &workspace.packages[..] } else { &app };
    let records = records::read(folder, packages);
    let crates = workspace.crates(folder);
    let gone = replaced(&records.builds, &crates, |build| {
        xtask.is_some_and(|xtask| made(folder, build, xtask))
    });
    let is_gone = |build: &&Build| gone.iter().any(|g| g.record == build.record);
    let kept: Vec<&Build> = records.builds.iter().filter(|b| !is_gone(b)).collect();

    let stems: HashSet<&str> = gone.iter().map(|b| b.stem.as_str()).collect();
    for path in older_cargo::entries(&folder.join("deps")) {
        if is_of(&path, &stems) && !path.is_symlink() {
            older_cargo::remove(&path)?;
        }
    }
    let mut incremental = 0;
    if own {
        // A crate with a record that can't be read may have a build that
        // nothing here accounts for.
        let names = records.builds.iter().map(|b| b.crate_name.as_str());
        let names = names.filter(|name| !records.unread.contains(*name));
        for path in unaccounted(folder, &names.collect(), &kept) {
            older_cargo::remove(&path)?;
            incremental += 1;
        }
    }
    // Last, so that a tidy cut short can be run again, and a library's after
    // those of the builds made from it, which show by it that they go.
    for build in gone.iter().rev() {
        older_cargo::remove(&build.record)?;
    }
    Ok(Cleared {
        builds: gone.len(),
        incremental,
    })
}

/// The replaced ones of `builds`, but for those to `spare`. Each comes after
/// the builds it was made from.
fn replaced<'a>(
    builds: &'a [Build],
    crates: &HashSet<String>,
    spare: impl Fn(&Build) -> bool,
) -> Vec<&'a Build> {
    let current = current(builds, crates);
    let (mut gone, mut left): (Vec<&Build>, Vec<&Build>) =
        builds.iter().filter(|b| !spare(b)).partition(|build| {
            let newer = current.get(&build.kind[..]);
            !fits(build, crates) || newer.is_some_and(|newer| replaces(newer, build))
        });
    // A test names the library by an ID that stays the same from one version
    // to the next, and says which build of it by the fingerprint.
    loop {
        let past: HashSet<u64> = gone.iter().filter_map(|b| b.fingerprint).collect();
        let (more, rest): (Vec<&Build>, Vec<&Build>) = left.into_iter().partition(|build| {
            let newer = current.get(&build.kind[..]);
            newer.is_some_and(|newer| build.ended < newer.ended)
                && build.made_from.iter().any(|made| past.contains(made))
        });
        if more.is_empty() {
            return gone;
        }
        gone.extend(more);
        left = rest;
    }
}

fn fits(build: &Build, crates: &HashSet<String>) -> bool {
    build.needs.iter().all(|(name, _)| crates.contains(name))
}

fn current<'a>(builds: &'a [Build], crates: &HashSet<String>) -> HashMap<&'a [String], &'a Build> {
    let mut current: HashMap<&[String], &Build> = HashMap::new();
    for build in builds.iter().filter(|b| fits(b, crates)) {
        let newest = current.entry(&build.kind).or_insert(build);
        if build.ended > newest.ended {
            *newest = build;
        }
    }
    current
}

/// Whether `build` was made for dependencies or a version of this project
/// that the `current` one shows to be past.
fn replaces(current: &Build, build: &Build) -> bool {
    let versions = (&build.version, &current.version);
    build.ended < current.ended
        && (build.needs != current.needs || matches!(versions, (Some(a), Some(b)) if a != b))
}

/// Whether `program` is the one `build` made: cargo links or copies it from
/// deps/ to where it runs from, with the same time.
fn made(folder: &Path, build: &Build, program: &Path) -> bool {
    let file = format!("{}{}", build.stem, std::env::consts::EXE_SUFFIX);
    let of = |path: &Path| {
        let file = path.metadata().ok()?;
        Some((file.len(), file.modified().ok()?))
    };
    let made = of(&folder.join("deps").join(file));
    made.is_some() && made == of(program)
}

/// Whether a file is a build's, such as `libname-<hash>.rlib` or
/// `name-<hash>.0abc.rcgu.o`.
fn is_of(path: &Path, stems: &HashSet<&str>) -> bool {
    let name = path.file_name().and_then(|n| n.to_str());
    name.and_then(|n| n.split('.').next()).is_some_and(|stem| {
        stems.contains(stem) || stem.strip_prefix("lib").is_some_and(|s| stems.contains(s))
    })
}

/// The incremental folders of the crates `names` that none of the `kept`
/// builds wrote. They have no record, so the time tells: a build's was last
/// written while it was compiled. A wrong guess costs one slower compile.
fn unaccounted(folder: &Path, names: &HashSet<&str>, kept: &[&Build]) -> Vec<PathBuf> {
    let mut found = folders_in(&folder.join("incremental"));
    found.retain(|path| {
        let name = path.file_name().and_then(|n| n.to_str());
        let Some((name, id)) = name.and_then(|n| n.rsplit_once('-')) else {
            return false;
        };
        let written = last_written(path);
        names.contains(name)
            && !id.is_empty()
            && id.bytes().all(|b| b.is_ascii_alphanumeric())
            && !kept
                .iter()
                .any(|b| b.crate_name == name && written.is_some_and(|at| wrote(b, at)))
    });
    found
}

fn wrote(build: &Build, at: SystemTime) -> bool {
    const ABOUT: Duration = Duration::from_secs(5);
    // One that started after the last one ended has failed, and what was
    // written since is its.
    let failed = build.started > build.ended;
    let first = build.started.min(build.ended);
    at + ABOUT >= first && (failed || at <= build.ended + ABOUT)
}

fn last_written(dir: &Path) -> Option<SystemTime> {
    let mut last: Option<SystemTime> = None;
    let mut waiting = vec![dir.to_path_buf()];
    while let Some(dir) = waiting.pop() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => waiting.push(entry.path()),
                _ => last = last.max(entry.metadata().and_then(|m| m.modified()).ok()),
            }
        }
    }
    last
}

#[cfg(test)]
#[path = "replaced_tests.rs"]
mod tests;
