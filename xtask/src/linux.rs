//! Linux installer: the binary, icons and a launcher in the person's own
//! folders, which needs no root, or under /usr/local for every user.

use crate::{build_release, icon, open_again, writable_dir};
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// The binary, the launcher and the icon go by this name, and so does the
/// window (`APP_ID` in src/main.rs): the desktop matches an open window to
/// its launcher by it, for the icon and the place in the dock.
const APP_ID: &str = "project-transfer";
/// What the hicolor icon theme has room for, from menus to docks on dense
/// screens.
const ICON_SIZES: [u32; 8] = [16, 24, 32, 48, 64, 128, 256, 512];

const NOT_ROOT: &str = "--all-users writes to /usr/local, which only root can change. Run the \
                        installer as root, or leave out --all-users to install it for yourself";

/// Where each part goes.
#[derive(Debug, PartialEq)]
pub struct Layout {
    pub bin: PathBuf,
    /// Desktops list the launchers in here in their app menus.
    pub applications: PathBuf,
    /// The hicolor icon theme, which every desktop looks in.
    pub icons: PathBuf,
}

impl Layout {
    /// The person's own folders: ~/.local/bin, and $XDG_DATA_HOME, which is
    /// ~/.local/share unless it names an absolute path.
    pub fn for_user(home: &Path, data_home: Option<PathBuf>) -> Layout {
        let data = data_home
            .filter(|d| d.is_absolute())
            .unwrap_or_else(|| home.join(".local/share"));
        Layout {
            bin: home.join(".local/bin"),
            applications: data.join("applications"),
            icons: data.join("icons/hicolor"),
        }
    }

    /// /usr/local, where software that didn't come from the package manager
    /// goes, and where desktops look before /usr.
    pub fn for_all_users() -> Layout {
        let share = Path::new("/usr/local/share");
        Layout {
            bin: "/usr/local/bin".into(),
            applications: share.join("applications"),
            icons: share.join("icons/hicolor"),
        }
    }
}

/// The launcher for the binary at `exe`. `StartupNotify` stays off because
/// the window never tells the desktop it has opened, which would leave a
/// busy pointer spinning until the desktop gives up.
pub fn desktop_entry(exe: &Path) -> Result<String> {
    let path = exe
        .to_str()
        .filter(|p| !p.chars().any(char::is_control))
        .with_context(|| {
            format!(
                "a launcher can't name {}; pass --dest with a plainer folder",
                exe.display()
            )
        })?;
    Ok(format!(
        "[Desktop Entry]
Type=Application
Name=Project Transfer
Comment=Mirror project folders between computers on your local network
Exec={}
Icon={APP_ID}
Terminal=false
Categories=Development;Utility;
StartupWMClass={APP_ID}
StartupNotify=false
",
        exec_arg(path)
    ))
}

/// One argument of an `Exec` line, as the Desktop Entry spec reads it: in
/// quotes, with `"`, `` ` ``, `$` and `\` escaped by a backslash, `%` doubled
/// for field codes, then every backslash doubled once more, since the whole
/// value is unescaped as a string before the quotes are read.
pub fn exec_arg(arg: &str) -> String {
    let mut out = String::from("\"");
    for c in arg.chars() {
        match c {
            '"' | '`' | '$' => {
                out.push_str(r"\\");
                out.push(c);
            }
            '\\' => out.push_str(r"\\\\"),
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn install(root: &Path, dest: Option<PathBuf>, all_users: bool, reopen: bool) -> Result<()> {
    let me = owner(Path::new("/proc/self"));
    let mut layout = if all_users {
        Layout::for_all_users()
    } else {
        if me == Some(0) {
            bail!(
                "do not run the installer as root to install it for yourself: it would land in \
                 root's home folder. Run it as your own user, or pass --all-users to install it \
                 for everyone"
            );
        }
        let home = PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?);
        Layout::for_user(&home, std::env::var_os("XDG_DATA_HOME").map(PathBuf::from))
    };
    if let Some(d) = dest {
        layout.bin = d;
    }
    // Before the build, which takes minutes, so a folder that can't be
    // written fails at once.
    for dir in [&layout.bin, &layout.applications, &layout.icons] {
        if std::fs::create_dir_all(dir).is_err() || !writable_dir(dir) {
            match all_users {
                true => bail!("{NOT_ROOT}"),
                false => bail!("{} is not writable; check its permissions", dir.display()),
            }
        }
    }
    let exe = build_release(root)?;
    let bin = layout.bin.canonicalize()?;
    let target = bin.join(APP_ID);
    // Written beside the old copy and renamed over it, so a failed install
    // leaves that one working. A copy that is open keeps running the old file.
    let staged = bin.join(format!(".{APP_ID}.new"));
    if let Err(e) = stage(&exe, &staged) {
        let _ = std::fs::remove_file(&staged);
        return Err(e.context(format!("could not copy the new build to {}", bin.display())));
    }
    let closed = close_running(&target, me);
    let placed = put_in_place(root, &layout, &staged, &target);
    // After a failure too, which left a copy that runs.
    if reopen && closed {
        open_again(&target);
    }
    placed?;
    println!("{}", target.display());
    if let Some(advice) = missing_library_advice(loadable) {
        eprintln!("{advice}");
    }
    Ok(())
}

/// What to install before the window can open, if anything. On X11, winit
/// loads libxkbcommon-x11 as the window opens and panics without it, which
/// a launcher doesn't show, so the app seems not to start. GTK desktops
/// such as Xfce don't need the library, so it can be missing. Installing it
/// brings libxkbcommon as well, which Wayland needs.
fn missing_library_advice(loadable: impl Fn(&str) -> bool) -> Option<&'static str> {
    if loadable("libxkbcommon-x11.so.0") {
        return None;
    }
    Some(
        "Project Transfer can't open its window on X11 without libxkbcommon-x11, which isn't \
         installed.\nInstall it with your package manager, then open Project Transfer:\n    \
         Debian or Ubuntu: sudo apt install libxkbcommon-x11-0\n    \
         Fedora: sudo dnf install libxkbcommon-x11",
    )
}

/// Whether the library `name` and the ones it needs load, found the way
/// the app finds them when it opens its window.
#[cfg(unix)]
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

#[cfg(not(unix))]
fn loadable(_name: &str) -> bool {
    true
}

/// Renames the staged copy over the old one, then adds the icons and the
/// launcher.
fn put_in_place(root: &Path, layout: &Layout, staged: &Path, target: &Path) -> Result<()> {
    if let Err(e) = std::fs::rename(staged, target) {
        let _ = std::fs::remove_file(staged);
        bail!("could not move the new copy into place: {e}; the old copy is unchanged");
    }
    install_icons(root, &layout.icons)?;
    let launcher = layout.applications.join(format!("{APP_ID}.desktop"));
    write_replacing(&launcher, desktop_entry(target)?.as_bytes())
}

/// Copies the build to `to`, runnable and on disk before it is renamed.
fn stage(exe: &Path, to: &Path) -> Result<()> {
    std::fs::copy(exe, to)?;
    set_runnable(to)?;
    std::fs::File::open(to)?.sync_all()?;
    Ok(())
}

fn install_icons(root: &Path, icons: &Path) -> Result<()> {
    let source = image::open(root.join("assets/icon.png"))
        .context("assets/icon.png is missing; run `cargo xtask icon`")?
        .to_rgba8();
    for px in ICON_SIZES {
        let dir = icons.join(format!("{px}x{px}/apps"));
        std::fs::create_dir_all(&dir)?;
        let mut png = std::io::Cursor::new(Vec::new());
        icon::resized(&source, px).write_to(&mut png, image::ImageFormat::Png)?;
        write_replacing(&dir.join(format!("{APP_ID}.png")), png.get_ref())?;
    }
    Ok(())
}

/// Writes beside `path` and renames over it, so a desktop reading it never
/// sees half a file.
fn write_replacing(path: &Path, bytes: &[u8]) -> Result<()> {
    let name = path.file_name().context("no file name")?.to_string_lossy();
    let tmp = path.with_file_name(format!(".{name}.new"));
    std::fs::write(&tmp, bytes)
        .and_then(|()| std::fs::rename(&tmp, path))
        .with_context(|| format!("could not write {}", path.display()))
}

/// The ids of the processes `uid` started that run the program at `exe`.
/// Linux shows each process's program as the link /proc/<id>/exe, with
/// " (deleted)" added once an install replaced the file.
fn running(exe: &Path, uid: Option<u32>) -> Vec<String> {
    let mut replaced = exe.as_os_str().to_owned();
    replaced.push(" (deleted)");
    let Ok(procs) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    procs
        .flatten()
        .filter(|p| owner(&p.path()) == uid)
        .filter(|p| {
            let program = std::fs::read_link(p.path().join("exe"));
            program.is_ok_and(|t| t == exe || t.as_os_str() == replaced)
        })
        .filter_map(|p| p.file_name().into_string().ok())
        .collect()
}

/// Asks a running copy to quit, then kills it after ten seconds. Says
/// whether one was running.
fn close_running(exe: &Path, uid: Option<u32>) -> bool {
    let ids = running(exe, uid);
    if ids.is_empty() {
        return false;
    }
    println!("Quitting the running Project Transfer");
    let _ = Command::new("kill").arg("-TERM").args(&ids).status();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !running(exe, uid).is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(200));
    }
    let left = running(exe, uid);
    if !left.is_empty() {
        let _ = Command::new("kill").arg("-KILL").args(&left).status();
        std::thread::sleep(Duration::from_millis(500));
    }
    true
}

#[cfg(unix)]
fn owner(path: &Path) -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path).ok().map(|m| m.uid())
}

#[cfg(not(unix))]
fn owner(_path: &Path) -> Option<u32> {
    None
}

#[cfg(unix)]
fn set_runnable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn set_runnable(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
#[path = "linux_tests.rs"]
mod tests;
