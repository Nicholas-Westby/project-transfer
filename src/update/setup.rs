//! Whether this copy can update itself here, and with what. An update is
//! the installer run from new source, so it needs what installing needed:
//! Rust, a C compiler, and a folder this user may change. The reasons are
//! shown in Settings, so each says what to do.

use super::{Installer, Step};
use crate::model::Os;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// The names the installer gives the app (xtask/src/mac.rs, windows.rs
/// and linux.rs). Under any other, it would install a second copy beside
/// this one and leave this one running.
const MAC_APP: &str = "Project Transfer.app";
const WINDOWS_EXE: &str = "Project Transfer.exe";
const LINUX_BIN: &str = "project-transfer";

/// What `this_computer` looks at, gathered so tests can stand in for it.
#[derive(Clone)]
pub(super) struct Computer<'a> {
    pub exe: &'a Path,
    pub os: Os,
    pub path: Option<&'a OsStr>,
    pub cargo_home: Option<PathBuf>,
    pub home: Option<PathBuf>,
    /// Apple's command line tools or Xcode, which a Mac builds with.
    pub apple_tools: bool,
    pub writable: &'a dyn Fn(&Path) -> bool,
}

/// How to install an update on this computer, or why it can't.
pub fn this_computer() -> Result<Installer, String> {
    let exe = std::env::current_exe().map_err(|e| {
        format!(
            "Project Transfer can't tell where it is installed ({e}), so it can't update \
             itself. Update it with the installer instead."
        )
    })?;
    let path = std::env::var_os("PATH");
    plan(&Computer {
        exe: &exe,
        os: Os::current(),
        path: path.as_deref(),
        cargo_home: std::env::var_os("CARGO_HOME").map(PathBuf::from),
        home: directories::UserDirs::new().map(|d| d.home_dir().to_path_buf()),
        apple_tools: apple_tools(),
        writable: &writable_dir,
    })
}

pub(super) fn plan(c: &Computer) -> Result<Installer, String> {
    let folder = install_folder(c.exe, c.os)?;
    if !(c.writable)(&folder) {
        return Err(format!(
            "Project Transfer can't update itself because you can't change {}. Update it \
             with the installer instead.",
            folder.display()
        ));
    }
    let cargo_name = if c.os == Os::Windows {
        "cargo.exe"
    } else {
        "cargo"
    };
    let dirs = cargo_dirs(c.cargo_home.clone(), c.home.clone(), c.os);
    let Some(cargo) = find_tool(cargo_name, c.path, &dirs) else {
        return Err(
            "Updating needs Rust, which this computer doesn't have. Install it from \
                    rustup.rs, then reopen Project Transfer."
                .into(),
        );
    };
    match c.os {
        Os::MacOs if !c.apple_tools => {
            return Err(
                "Updating needs Apple's command line tools. Install them with \
                        xcode-select --install in Terminal, then reopen Project Transfer."
                    .into(),
            );
        }
        // The same check as ./install: cargo stops at "linker `cc` not found".
        Os::Linux if find_tool("cc", c.path, &[]).is_none() => {
            return Err("Updating needs a C compiler, and none was found. Install \
                        build-essential (Debian, Ubuntu) or gcc (Fedora), then reopen \
                        Project Transfer."
                .into());
        }
        _ => {}
    }
    Ok(installer(&cargo, &folder, c.path, c.os))
}

/// The folder the installer put this copy in, which an update goes to.
pub fn install_folder(exe: &Path, os: Os) -> Result<PathBuf, String> {
    let wrong = |name: &str| {
        format!(
            "Project Transfer can only update itself under its own name, {name}. Rename it \
             back, or update it with the installer."
        )
    };
    let folder = match os {
        // <folder>/Project Transfer.app/Contents/MacOS/<binary>
        Os::MacOs => exe
            .parent()
            .filter(|d| d.ends_with("Contents/MacOS"))
            .and_then(Path::parent)
            .and_then(Path::parent)
            .filter(|app| app.file_name() == Some(OsStr::new(MAC_APP)))
            .and_then(Path::parent)
            .ok_or_else(|| wrong(MAC_APP))?,
        Os::Windows | Os::Linux => {
            let name = if os == Os::Windows {
                WINDOWS_EXE
            } else {
                LINUX_BIN
            };
            let file = exe.file_name().map(|n| n.to_string_lossy().into_owned());
            // Linux adds this to the name of a binary replaced while it ran.
            let file = file.as_deref().map(|f| f.trim_end_matches(" (deleted)"));
            if file != Some(name) {
                return Err(wrong(name));
            }
            exe.parent().ok_or_else(|| wrong(name))?
        }
    };
    Ok(folder.to_path_buf())
}

/// The first program called `name` in the PATH folders, then in `extra`.
pub fn find_tool(name: &str, path: Option<&OsStr>, extra: &[PathBuf]) -> Option<PathBuf> {
    let on_path: Vec<PathBuf> = path
        .map(|p| std::env::split_paths(p).collect())
        .unwrap_or_default();
    on_path
        .iter()
        .chain(extra)
        // An empty or relative entry means whatever folder the app runs in.
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|file| runnable(file))
}

/// Where Rust's cargo usually is besides the PATH, which a desktop's often
/// lacks: rustup's folder, as ./install adds it, and on a Mac Homebrew's.
/// The first found only builds the installer, which looks in the same
/// folders and builds the app with the newest Rust there
/// (xtask/src/toolchain.rs).
pub fn cargo_dirs(cargo_home: Option<PathBuf>, home: Option<PathBuf>, os: Os) -> Vec<PathBuf> {
    let rustup = cargo_home
        .filter(|c| !c.as_os_str().is_empty())
        .or_else(|| home.map(|h| h.join(".cargo")));
    let mut dirs: Vec<PathBuf> = rustup.map(|c| c.join("bin")).into_iter().collect();
    if os == Os::MacOs {
        dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    }
    dirs
}

/// Builds the source's own installer with cargo, into the source folder's
/// `target` whatever cargo is set up to use, then runs it into `dest`;
/// `--reopen` brings the app back once the installer has closed it. The
/// PATH gains cargo's folder, where rustc is too.
pub fn installer(cargo: &Path, dest: &Path, path: Option<&OsStr>, os: Os) -> Installer {
    let mut dirs: Vec<PathBuf> = path
        .map(|p| std::env::split_paths(p).collect())
        .unwrap_or_default();
    let path = match cargo.parent() {
        Some(dir) if !dirs.iter().any(|d| d == dir) => {
            dirs.push(dir.to_path_buf());
            std::env::join_paths(dirs).ok()
        }
        _ => None,
    };
    let build = ["build", "--package", "xtask", "--target-dir", "target"];
    let mut args: Vec<OsString> = ["install", "--dest"].map(OsString::from).into();
    args.push(dest.as_os_str().to_owned());
    args.push("--reopen".into());
    let xtask = if os == Os::Windows {
        "xtask.exe"
    } else {
        "xtask"
    };
    Installer {
        build: Step {
            program: cargo.to_path_buf(),
            args: build.map(OsString::from).into(),
        },
        install: Step {
            program: Path::new("target").join("debug").join(xtask),
            args,
        },
        path,
    }
}

fn runnable(file: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(file) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        meta.is_file()
    }
}

/// Whether this user may change `dir`. Asked of the system rather than
/// found by trying, since it runs at every start, often on /Applications.
#[cfg(unix)]
pub(super) fn writable_dir(dir: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `c` is a valid NUL-terminated string for the whole call.
    unsafe { libc::access(c.as_ptr(), libc::W_OK) == 0 }
}

/// Windows has no cheap way to ask, so this tries, as the installer does.
#[cfg(not(unix))]
pub(super) fn writable_dir(dir: &Path) -> bool {
    let probe = dir.join(format!(".write-test-{}", std::process::id()));
    let ok = std::fs::create_dir(&probe).is_ok();
    let _ = std::fs::remove_dir(&probe);
    ok
}

#[cfg(target_os = "macos")]
fn apple_tools() -> bool {
    // What xcode-select chose, or where either of Apple's installs goes.
    let chosen = std::fs::read_link("/var/db/xcode_select_link").is_ok_and(|p| p.is_dir());
    chosen
        || Path::new("/Library/Developer/CommandLineTools/usr/bin/clang").is_file()
        || Path::new("/Applications/Xcode.app/Contents/Developer").is_dir()
}

#[cfg(not(target_os = "macos"))]
fn apple_tools() -> bool {
    false
}

#[cfg(test)]
#[path = "setup_tests.rs"]
mod tests;
