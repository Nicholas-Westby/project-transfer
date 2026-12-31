//! Finds a program as a command would.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static FOLDERS: LazyLock<Folders> = LazyLock::new(|| {
    let path = std::env::var_os("PATH").unwrap_or_default();
    Folders::of(&path, super::this_system::on_network)
});

/// The programs called `name` that the `PATH` leads to, in its order. One
/// that `leads_away` isn't looked at.
pub fn on_path(name: &str) -> Vec<PathBuf> {
    FOLDERS.programs(name, leads_away)
}

/// Whether `file` is a link to one on another computer.
pub fn leads_away(file: &Path) -> bool {
    file.is_symlink() && super::this_system::on_network(file)
}

/// How many folders of the `PATH` are on another computer. Nothing is
/// looked for there: one that is away takes 20 seconds to say so.
pub fn away() -> usize {
    FOLDERS.away
}

/// The `PATH` without those, where there are any. Some tools look through
/// it themselves, as `env` does for what runs a script.
pub fn for_a_tool() -> Option<&'static OsStr> {
    FOLDERS.rest.as_deref()
}

struct Folders {
    here: Vec<PathBuf>,
    away: usize,
    rest: Option<OsString>,
}

impl Folders {
    /// Those in `path`. One that it doesn't give in full is a folder of
    /// whoever starts a program.
    fn of(path: &OsStr, away: impl Fn(&Path) -> bool) -> Folders {
        let given = std::env::split_paths(path);
        let (away, mut here): (Vec<_>, Vec<_>) = given.partition(|f| f.is_absolute() && away(f));
        let rest = std::env::join_paths(&here).ok();
        here.retain(|f| f.is_absolute());
        Folders {
            here,
            away: away.len(),
            rest: rest.filter(|_| !away.is_empty()),
        }
    }

    fn programs(&self, name: &str, away: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = Vec::new();
        for file in self.here.iter().flat_map(|f| files(f, name)) {
            if (away(&file) || runs(&file)) && !found.contains(&file) {
                found.push(file);
            }
        }
        found
    }
}

#[cfg(windows)]
pub(super) fn files(folder: &Path, name: &str) -> Vec<PathBuf> {
    // As Windows looks for one that is named without its ending.
    let endings = ["com", "exe", "bat", "cmd"];
    endings
        .map(|end| folder.join(format!("{name}.{end}")))
        .to_vec()
}

#[cfg(not(windows))]
pub(super) fn files(folder: &Path, name: &str) -> Vec<PathBuf> {
    vec![folder.join(name)]
}

/// Whether `file` is there to be run.
#[cfg(windows)]
fn runs(file: &Path) -> bool {
    // By the entry itself: what the Store puts there for its apps can't be
    // opened as a file.
    let there = file.symlink_metadata().is_ok_and(|m| !m.is_dir());
    there && !starts_linux(file)
}

/// The system's own `bash` starts a virtual machine, which takes seconds
/// and memory and has nothing to do with this system's tools.
#[cfg(windows)]
fn starts_linux(file: &Path) -> bool {
    let name = file.file_name().unwrap_or_default().to_ascii_lowercase();
    let folder = file.parent().and_then(Path::file_name).unwrap_or_default();
    let folder = folder.to_ascii_lowercase();
    name == "bash.exe" && (folder == "system32" || folder == "windowsapps")
}

#[cfg(unix)]
fn runs(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let there = file.metadata();
    there.is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
mod tests {
    use super::super::testing::program;
    use super::*;
    use std::fs;

    fn in_folders(path: &OsStr, name: &str) -> Vec<PathBuf> {
        Folders::of(path, |_| false).programs(name, |_| false)
    }

    #[test]
    fn a_program_is_the_first_of_its_name_in_a_folder_given_in_full() {
        let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let second = program(two.path(), "tool", "echo 2");
        let paths = [
            Path::new("."),
            Path::new(""),
            one.path(),
            two.path(),
            two.path(),
        ];
        let path = std::env::join_paths(paths).unwrap();
        assert_eq!(in_folders(&path, "tool"), std::slice::from_ref(&second));
        let first = program(one.path(), "tool", "echo 1");
        assert_eq!(in_folders(&path, "tool"), [first, second]);
        assert!(in_folders(&path, "other").is_empty());
        // A folder of that name is no program.
        fs::create_dir(files(one.path(), "folder").pop().unwrap()).unwrap();
        assert!(in_folders(&path, "folder").is_empty());
    }

    #[test]
    fn a_folder_on_another_computer_is_counted_and_never_looked_into() {
        let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let own = program(here.path(), "tool", "echo 1");
        program(there.path(), "tool", "echo 2");
        let path = std::env::join_paths([there.path(), here.path()]).unwrap();
        let folders = Folders::of(&path, |f| f == there.path());
        assert_eq!(folders.programs("tool", |_| false), [own]);
        assert_eq!(folders.away, 1);
        // Nor do the tools that look through the `PATH` themselves.
        assert_eq!(folders.rest.as_deref(), Some(here.path().as_os_str()));
        assert_eq!(Folders::of(&path, |_| false).rest, None, "as it is");
        // The folders of this computer aren't taken for one.
        assert!(!super::super::this_system::on_network(here.path()));
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_nobody_may_run_is_no_program() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("notes"), "echo 1").unwrap();
        assert!(in_folders(dir.path().as_os_str(), "notes").is_empty());
    }

    /// By the link alone: nothing behind this one says that it can run.
    #[cfg(unix)]
    #[test]
    fn a_program_that_is_a_link_to_another_computer_is_not_looked_at() {
        let dir = tempfile::tempdir().unwrap();
        let tool = dir.path().join("tool");
        std::os::unix::fs::symlink(dir.path().join("away"), &tool).unwrap();
        let path = dir.path().as_os_str();
        assert!(in_folders(path, "tool").is_empty());
        let folders = Folders::of(path, |_| false);
        let found = folders.programs("tool", |f| f == tool);
        assert_eq!(found, [tool]);
    }

    /// It starts a virtual machine.
    #[cfg(windows)]
    #[test]
    fn the_bash_of_windows_itself_is_never_started() {
        assert!(starts_linux(Path::new(r"C:\Windows\System32\bash.exe")));
        assert!(starts_linux(Path::new(
            r"C:\Users\ana\AppData\Local\Microsoft\WindowsApps\bash.exe"
        )));
        assert!(!starts_linux(Path::new(
            r"C:\Program Files\Git\bin\bash.exe"
        )));
        assert!(!starts_linux(Path::new(r"C:\Windows\System32\where.exe")));
    }
}
