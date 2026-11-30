//! Which Rust the installer builds with. `cargo xtask` names the cargo that
//! runs it, and that one builds. An update runs the installer straight from
//! the app instead, with the app's PATH plus the folder of the first cargo
//! the app found (src/update/setup.rs). Where there's more than one Rust,
//! that may be one too old for the source on main, such as rustup's left at
//! an old stable beside a newer Homebrew one. So then the newest Rust found
//! builds.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

/// A Rust release as cargo numbers it: 1.98.0 is (1, 98, 0).
pub type Version = (u32, u32, u32);

const EXE: &str = if cfg!(windows) { "cargo.exe" } else { "cargo" };

/// A cargo to run, and the PATH to run it with when it needs its own.
#[derive(Debug, PartialEq)]
pub struct Cargo {
    pub program: PathBuf,
    pub path: Option<OsString>,
}

impl Cargo {
    /// This cargo, to run in `root`.
    pub fn command(&self, root: &Path) -> Command {
        let mut cmd = Command::new(&self.program);
        cmd.current_dir(root);
        if let Some(path) = &self.path {
            cmd.env("PATH", path);
        }
        cmd
    }
}

/// The cargo every task runs, chosen once.
pub fn cargo() -> &'static Cargo {
    static CHOSEN: OnceLock<Cargo> = OnceLock::new();
    CHOSEN.get_or_init(|| {
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
        let usual = usual_folders(
            std::env::var_os("CARGO_HOME").map(PathBuf::from),
            home.map(PathBuf::from),
            cfg!(target_os = "macos"),
        );
        let path = std::env::var_os("PATH");
        let root = crate::repo_root();
        choose(std::env::var_os("CARGO"), path.as_deref(), &usual, &root)
    })
}

/// `cargo` when it's set, else the newest Rust in the PATH's folders and
/// the `usual` ones, else whatever `cargo` the PATH finds.
pub fn choose(
    cargo: Option<OsString>,
    path: Option<&OsStr>,
    usual: &[PathBuf],
    root: &Path,
) -> Cargo {
    if let Some(cargo) = cargo.filter(|c| !c.is_empty()) {
        return Cargo {
            program: cargo.into(),
            path: None,
        };
    }
    let found = cargos_in(&folders(path, usual), root);
    for (file, v) in &found {
        println!("Found Rust {} at {}", show(*v), file.display());
    }
    let Some((program, v)) = newest(&found) else {
        // Running it then says what's wrong, such as that there's none.
        return Cargo {
            program: "cargo".into(),
            path: None,
        };
    };
    println!(
        "Building with Rust {} at {}, the newest",
        show(*v),
        program.display()
    );
    Cargo {
        path: first_on_path(program, path),
        program: program.clone(),
    }
}

/// The PATH's folders, then the `usual` ones it lacks.
pub fn folders(path: Option<&OsStr>, usual: &[PathBuf]) -> Vec<PathBuf> {
    let on_path: Vec<PathBuf> = path
        .map(|p| std::env::split_paths(p).collect())
        .unwrap_or_default();
    let mut dirs: Vec<PathBuf> = Vec::new();
    // An empty or relative entry means whatever folder xtask runs in.
    for dir in on_path.into_iter().chain(usual.iter().cloned()) {
        if dir.is_absolute() && !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs
}

/// Where Rust usually is when the PATH lacks it, which a desktop's often
/// does: rustup's folder and, on a Mac, Homebrew's. The app looks in the
/// same ones (`cargo_dirs` in src/update/setup.rs).
pub fn usual_folders(
    cargo_home: Option<PathBuf>,
    home: Option<PathBuf>,
    mac: bool,
) -> Vec<PathBuf> {
    let rustup = cargo_home
        .filter(|c| !c.as_os_str().is_empty())
        .or_else(|| home.map(|h| h.join(".cargo")));
    let mut dirs: Vec<PathBuf> = rustup.map(|c| c.join("bin")).into_iter().collect();
    if mac {
        dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    }
    dirs
}

/// Each cargo in `folders` that runs, with its version.
fn cargos_in(folders: &[PathBuf], root: &Path) -> Vec<(PathBuf, Version)> {
    folders
        .iter()
        .map(|dir| dir.join(EXE))
        .filter(|file| file.is_file())
        .filter_map(|file| Some((file.clone(), version_of(&file, root)?)))
        .collect()
}

/// What `cargo --version` says. It's asked in `root`, where rustup's cargo
/// answers for the toolchain it would build with there.
fn version_of(cargo: &Path, root: &Path) -> Option<Version> {
    let out = Command::new(cargo)
        .arg("--version")
        .current_dir(root)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    match out.status.success() {
        true => parse_version(&String::from_utf8_lossy(&out.stdout)),
        false => None,
    }
}

/// The version in what `cargo --version` prints, such as
/// "cargo 1.98.0 (797e8a9bc 2026-08-05) (Homebrew)" or a nightly's
/// "cargo 1.100.0-nightly (…)".
pub fn parse_version(said: &str) -> Option<Version> {
    let mut words = said.split_whitespace();
    if words.next()? != "cargo" {
        return None;
    }
    let release = words.next()?.split('-').next()?;
    let parts: Vec<u32> = release
        .split('.')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    match parts[..] {
        [major, minor, patch] => Some((major, minor, patch)),
        _ => None,
    }
}

/// The newest of `found`, and the first of those equally new.
pub fn newest(found: &[(PathBuf, Version)]) -> Option<&(PathBuf, Version)> {
    found
        .iter()
        .reduce(|best, next| if next.1 > best.1 { next } else { best })
}

/// `path` with `cargo`'s folder first. cargo runs the first rustc on the
/// PATH, so Homebrew's cargo with rustup's folder ahead runs rustup's rustc.
pub fn first_on_path(cargo: &Path, path: Option<&OsStr>) -> Option<OsString> {
    let dir = cargo.parent()?;
    let rest = std::env::split_paths(path?).filter(|d| d != dir);
    std::env::join_paths(std::iter::once(dir.to_path_buf()).chain(rest)).ok()
}

fn show((major, minor, patch): Version) -> String {
    format!("{major}.{minor}.{patch}")
}

#[cfg(test)]
#[path = "toolchain_tests.rs"]
mod tests;
