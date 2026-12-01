//! The package that brings libxkbcommon-x11: whether the library is there,
//! and the command that installs it on this system. The app shows that
//! command when its window can't open, and the installer, which includes
//! this file (xtask/src/linux.rs), prints the same one. So this file uses
//! nothing but std and libc, which both have.

use std::path::Path;

/// The names winit (through xkbcommon-dl) tries, in its order.
const LIBRARY: [&str; 2] = ["libxkbcommon-x11.so.0", "libxkbcommon-x11.so"];
/// Where apt keeps the package lists `apt update` fetches.
const APT_LISTS: &str = "/var/lib/apt/lists";

/// Whether winit would find the library under either of its names.
pub(super) fn installed() -> bool {
    LIBRARY.iter().any(|name| loadable(name))
}

/// The command that installs the library here, if this system's family is
/// one whose package manager and package name are known.
pub(super) fn install_command() -> Option<&'static str> {
    // /usr/lib/os-release is the spec's fallback, for systems keeping it only there.
    let os_release = std::fs::read_to_string("/etc/os-release")
        .or_else(|_| std::fs::read_to_string("/usr/lib/os-release"))
        .unwrap_or_default();
    command_for(&os_release, apt_lists_present(Path::new(APT_LISTS)))
}

/// The command for the system `os_release` (the text of /etc/os-release)
/// describes. `apt_lists` says whether apt has package lists: images made
/// for containers come without them, and until `apt update` fetches them
/// apt finds no package at all.
fn command_for(os_release: &str, apt_lists: bool) -> Option<&'static str> {
    let field = |key: &str| {
        os_release
            .lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
            .map_or("", |value| value.trim().trim_matches(['"', '\'']))
    };
    // A derivative names itself first and the systems it follows after.
    std::iter::once(field("ID"))
        .chain(field("ID_LIKE").split_whitespace())
        .find_map(|id| match id {
            "debian" | "ubuntu" if apt_lists => Some("sudo apt install libxkbcommon-x11-0"),
            "debian" | "ubuntu" => Some("sudo apt update && sudo apt install libxkbcommon-x11-0"),
            "fedora" | "rhel" | "centos" => Some("sudo dnf install libxkbcommon-x11"),
            "opensuse" | "suse" => Some("sudo zypper install libxkbcommon-x11-0"),
            "arch" => Some("sudo pacman -S libxkbcommon-x11"),
            _ => None,
        })
}

/// Whether `dir` holds package lists, one `…_Packages` file (compressed or
/// not) per source.
fn apt_lists_present(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|e| e.file_name().to_string_lossy().contains("_Packages"))
    })
}

/// Whether the library `name`, and the ones it needs, load the way winit
/// loads them.
#[cfg(target_os = "linux")]
fn loadable(name: &str) -> bool {
    let Ok(name) = std::ffi::CString::new(name) else {
        return false;
    };
    // SAFETY: the name is a C string that outlives the call, and the handle
    // is closed right away without anything in the library being used.
    unsafe {
        let handle = libc::dlopen(name.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL);
        if handle.is_null() {
            return false;
        }
        libc::dlclose(handle);
    }
    true
}

#[cfg(not(target_os = "linux"))]
fn loadable(_name: &str) -> bool {
    true
}

#[cfg(test)]
#[path = "package_tests.rs"]
mod tests;
