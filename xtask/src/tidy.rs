//! `cargo xtask tidy`: clears this project's replaced builds out of target/.
//! Each commit counts the version up, and cargo builds every version anew
//! without clearing the one before, which comes to about 5 GB a version.
//! With `--all`, all of the app's builds go, also those in use. Either way
//! the compiled dependencies stay, as they change little and take longest.

#[cfg(test)]
mod fake;
mod incremental;
mod older_cargo;
mod records;
pub mod reminder;
mod replaced;
mod running;
mod workspace;

use crate::{run as run_command, target_dir, toolchain};
use anyhow::{Context, Result, bail};
use replaced::Cleared;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use workspace::Workspace;

const PACKAGE: &str = "project-transfer";

/// A folder cargo builds in, such as target/debug.
#[derive(Debug, PartialEq)]
struct Builds {
    path: PathBuf,
    profile: String,
    /// The system it builds for, when a `--target` named one.
    system: Option<String>,
}

pub fn run(root: &Path, all: bool) -> Result<()> {
    let workspace = (!all).then(|| Workspace::read(root)).transpose()?;
    let target = target_dir(root)?;
    let builds = build_folders(&target);
    check_idle(&target, &builds)?;
    let before = size(&target);
    // Measuring takes a moment, and between two test programs none runs.
    check_idle(&target, &builds)?;
    let Some(workspace) = workspace else {
        for folder in &builds {
            clear(root, &target, folder)?;
        }
        let after = size(&target);
        println!("{}", said_of_all(before, after));
        return Ok(());
    };
    let (cleared, whole) = clear_replaced(root, &target, &builds, &workspace)?;
    let after = size(&target);
    println!("{}", said(&cleared, &whole, before, after));
    Ok(())
}

/// Clears the replaced builds, and returns the folders where they can't be
/// told from the others, in which all of this project's builds went.
fn clear_replaced<'a>(
    root: &Path,
    target: &Path,
    builds: &'a [Builds],
    workspace: &Workspace,
) -> Result<(Cleared, Vec<&'a Path>)> {
    let xtask = std::env::current_exe().ok();
    let (mut cleared, mut whole) = (Cleared::default(), Vec::new());
    for folder in builds {
        if newer_layout(&folder.path, &workspace.packages) {
            clear(root, target, folder)?;
            whole.push(folder.path.as_path());
            continue;
        }
        let _held = hold(&folder.path)?;
        let own = is_own(root, target);
        let here = replaced::clear(&folder.path, workspace, own, xtask.as_deref())?;
        cleared.builds += here.builds;
        cleared.incremental += here.incremental;
    }
    Ok((cleared, whole))
}

/// Whether cargo 1.100 or later built any of `packages` in `folder`. It keeps
/// each package's builds, records included, in a folder of the package's own.
fn newer_layout(folder: &Path, packages: &[String]) -> bool {
    packages
        .iter()
        .flat_map(|package| folders_in(&folder.join("build").join(package)))
        .any(|build| build.join("fingerprint").is_dir())
}

/// Whether no other workspace builds in `target`.
fn is_own(root: &Path, target: &Path) -> bool {
    target == root.join("target") && !target.is_symlink()
}

fn said_of_all(before: u64, after: u64) -> String {
    format!(
        "Cleared {} of this project's old builds. target/ now takes up {}, with the compiled \
         dependencies kept.",
        gigabytes(before.saturating_sub(after)),
        gigabytes(after)
    )
}

fn said(cleared: &Cleared, whole: &[&Path], before: u64, after: u64) -> String {
    if !whole.is_empty() {
        let whole: Vec<_> = whole.iter().map(|p| p.display().to_string()).collect();
        return format!(
            "{} The Rust that built in {} keeps its builds in a way that tidy can't tell the \
             replaced ones by yet, so all of the app's builds there went, and the next build \
             compiles the project again.",
            said_of_all(before, after),
            whole.join(" and ")
        );
    }
    if *cleared == Cleared::default() {
        return "Nothing to clear: no build of this project is known to be replaced. `cargo xtask \
                tidy --all` clears every build of the app."
            .to_string();
    }
    let count = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    format!(
        "Cleared {}: {} and {}. target/ now takes up {}. The builds in use were kept, so nothing \
         has to be compiled again.",
        gigabytes(before.saturating_sub(after)),
        count(cleared.builds, "replaced build"),
        count(cleared.incremental, "incremental folder"),
        gigabytes(after)
    )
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

/// Clears every build of the app in `folder`.
fn clear(root: &Path, target: &Path, folder: &Builds) -> Result<()> {
    {
        let _held = hold(&folder.path)?;
        // Cargo knows the current targets. Older test names are still
        // in the fingerprints, which both cleanups below remove.
        if is_own(root, target) {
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
