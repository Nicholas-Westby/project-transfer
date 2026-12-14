//! `cargo xtask tidy`: clears this project's own old builds out of target/.
//! Each commit counts the version up, and cargo builds every version anew
//! without clearing the one before, which comes to about 5 GB a version.
//! The compiled dependencies stay, as they change little and take longest.

mod incremental;
mod older_cargo;
pub mod reminder;
mod running;

use crate::{run as run_command, target_dir, toolchain};
use anyhow::{Context, Result, bail};
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};

const PACKAGE: &str = "project-transfer";

/// A folder cargo builds in, such as target/debug.
#[derive(Debug, PartialEq)]
struct Builds {
    path: PathBuf,
    profile: String,
    /// The system it builds for, when a `--target` named one.
    system: Option<String>,
}

pub fn run(root: &Path) -> Result<()> {
    let target = target_dir(root)?;
    let builds = build_folders(&target);
    check_idle(&target, &builds)?;
    let before = size(&target);
    // Measuring takes a moment, and between two test programs none runs.
    check_idle(&target, &builds)?;
    for folder in &builds {
        clear(root, &target, folder)?;
    }
    let after = size(&target);
    println!(
        "Cleared {} of this project's old builds. target/ now takes up {}, with the compiled \
         dependencies kept.",
        gigabytes(before.saturating_sub(after)),
        gigabytes(after)
    );
    Ok(())
}

/// The folders cargo has built in: each profile's, and those under a folder
/// named after the system a `--target` asked for. Cargo keeps a lock file in
/// each.
fn build_folders(target: &Path) -> Vec<Builds> {
    let profile = |path: PathBuf, system: Option<&Path>| {
        let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
        let profile = match name(&path)?.as_str() {
            "debug" => "dev".to_string(),
            other => other.to_string(),
        };
        path.join(LOCK).is_file().then(|| Builds {
            profile,
            system: system.and_then(name),
            path,
        })
    };
    let mut found = Vec::new();
    for dir in folders_in(target) {
        match profile(dir.clone(), None) {
            Some(builds) => found.push(builds),
            None => found.extend(
                folders_in(&dir)
                    .into_iter()
                    .filter_map(|inner| profile(inner, Some(&dir))),
            ),
        }
    }
    found
}

fn folders_in(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    found.sort();
    found
}

/// Fails while a build is under way or a program runs from `target`:
/// cargo would wait for the build, but clear a running test's files.
fn check_idle(target: &Path, builds: &[Builds]) -> Result<()> {
    for folder in builds {
        hold(&folder.path)?;
    }
    if let Some(program) = running::from(target) {
        bail!(
            "{program} is running from target/, so nothing was cleared. Run `cargo xtask tidy` \
             again once it has ended"
        );
    }
    Ok(())
}

const LOCK: &str = ".cargo-lock";

/// Keeps builds out of `folder` for as long as the returned file is open,
/// by the lock cargo takes for each.
fn hold(folder: &Path) -> Result<File> {
    let path = folder.join(LOCK);
    let file = File::open(&path).with_context(|| format!("could not open {}", path.display()))?;
    match file.try_lock() {
        Err(TryLockError::WouldBlock) => bail!(
            "cargo is building in {}, so the old builds there were left alone. Run `cargo xtask \
             tidy` again once it is done",
            folder.display()
        ),
        // On a drive that has no locks, cargo builds without them too.
        Ok(()) | Err(TryLockError::Error(_)) => {}
    }
    // Both read_dir and cargo clean can follow a link below this profile
    // and clear files outside the chosen target directory.
    for dir in [
        folder.join(".fingerprint"),
        folder.join("deps"),
        folder.join("build"),
        folder.join("build").join(PACKAGE),
        folder.join("incremental"),
        folder.join("examples"),
    ] {
        if dir.is_symlink() {
            bail!(
                "{} is a symbolic link. Use a regular directory there before running tidy",
                dir.display()
            );
        }
    }
    Ok(file)
}

fn clear(root: &Path, target: &Path, folder: &Builds) -> Result<()> {
    {
        let _held = hold(&folder.path)?;
        // Cargo knows the current targets. Older test names are still
        // in the fingerprints, which both cleanups below remove.
        if target == root.join("target") && !target.is_symlink() {
            incremental::clear(&folder.path)?;
        }
        older_cargo::clear(&folder.path)?;
    }
    let mut clean = toolchain::cargo().command(root);
    clean.args(["clean", "--quiet", "--package", PACKAGE]);
    clean.args(["--profile", &folder.profile, "--target-dir"]);
    clean.arg(target);
    if let Some(system) = &folder.system {
        clean.args(["--target", system]);
    }
    run_command(&mut clean)
}

/// How many bytes the files under `dir` hold.
fn size(dir: &Path) -> u64 {
    let (mut total, mut waiting) = (0, vec![dir.to_path_buf()]);
    while let Some(dir) = waiting.pop() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            // Neither follows a link. A file a build removes meanwhile is
            // left out.
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => waiting.push(entry.path()),
                _ => total += entry.metadata().map_or(0, |m| m.len()),
            }
        }
    }
    total
}

fn gigabytes(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / f64::from(1 << 30))
}

#[cfg(test)]
#[path = "tidy_tests.rs"]
mod tests;
