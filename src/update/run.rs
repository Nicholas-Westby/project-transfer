//! Running the installer, and what an update leaves for the next start.
//! The installer closes this copy before it swaps in the new one, so the
//! copy that started an update never sees it finish. It leaves
//! `update.json` in the data home instead, and the next start reads it.

use super::{Step, Version};
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use tracing::{info, warn};

/// Every download folder's name starts with this, and nothing else is ever
/// removed as one. Short, as Windows paths under it get long in a build.
const PREFIX: &str = "pt-update-";
const RANDOM: usize = 12;
const MARKER: &str = "update.json";
/// The longest a build plausibly takes. After it, a pid still alive is
/// more likely another program's than the installer's.
pub(crate) const LONGEST_RUN: Duration = Duration::from_secs(2 * 60 * 60);
/// After this no update uses its folder any more, in another copy of the app
/// either: well past the longest run.
pub(crate) const ABANDONED: Duration = Duration::from_secs(24 * 60 * 60);

/// An update under way, saved before its installer may close this copy.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    /// The version being installed.
    pub version: String,
    /// The version that started it.
    pub from: String,
    pub folder: PathBuf,
    /// The installer's process.
    pub pid: u32,
    pub started_ms: i64,
}

/// How an update a marker describes went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resume {
    /// This copy is that version or newer.
    Updated,
    /// The installer is still at work: this copy was quit and opened again
    /// meanwhile.
    Running,
    /// It ended without installing.
    Failed,
}

/// A new, empty folder for one update's download and build, which only
/// this user can read.
pub fn new_folder(scratch: &Path) -> io::Result<PathBuf> {
    std::fs::create_dir_all(scratch)?;
    let random = uuid::Uuid::new_v4().simple().to_string();
    let dir = scratch.join(format!("{PREFIX}{}", &random[..RANDOM]));
    #[cfg_attr(not(unix), expect(unused_mut))]
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    // Fails if it exists, so nobody else's folder is ever built in.
    builder.create(&dir)?;
    Ok(dir)
}

/// Starts one step of the installer in the source folder `src`, its output
/// added to the end of `log`. The installer must outlive this copy, which
/// it closes.
pub fn start(step: &Step, path: Option<&OsStr>, src: &Path, log: &Path) -> io::Result<Child> {
    let out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)?;
    let err = out.try_clone()?;
    let mut cmd = Command::new(in_folder(src, &step.program));
    cmd.args(&step.args)
        .current_dir(src)
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err);
    if let Some(path) = path {
        cmd.env("PATH", path);
    }
    detach(&mut cmd);
    cmd.spawn()
}

/// `target/debug/xtask` is in the source folder, while a bare name such as
/// `cargo` is looked for on the PATH. Which folder a relative program is
/// found from otherwise differs between systems.
fn in_folder(src: &Path, program: &Path) -> PathBuf {
    match program.is_relative() && program.components().count() > 1 {
        true => src.join(program),
        false => program.to_path_buf(),
    }
}

/// Its own process group, so what stops this copy's group, such as Ctrl-C
/// in the terminal it was started from, leaves the installer running.
#[cfg(unix)]
fn detach(cmd: &mut Command) {
    std::os::unix::process::CommandExt::process_group(cmd, 0);
}

/// No console: cargo, rustc and the linker would each open a window.
#[cfg(windows)]
fn detach(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
}

/// Whether the process `pid` is running and this user's.
#[cfg(unix)]
pub fn alive(pid: u32) -> bool {
    // Zero and below name process groups, not a process.
    match i32::try_from(pid) {
        // SAFETY: signal 0 checks the process exists and sends nothing.
        Ok(pid) if pid > 0 => unsafe { libc::kill(pid, 0) == 0 },
        _ => false,
    }
}

#[cfg(windows)]
pub fn alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    if pid == 0 {
        return false;
    }
    // SAFETY: the handle is checked before use and closed once, here.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code = 0u32;
        let read = GetExitCodeProcess(handle, &mut code) != 0;
        CloseHandle(handle);
        read && code == STILL_ACTIVE as u32
    }
}

/// The line of the installer's output that best says why it stopped: the
/// last error cargo or the installer printed, or else its last line.
pub fn failure_line(log: &str) -> Option<String> {
    let is_error = |l: &&str| l.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("error"));
    let mut lines = log.lines().map(str::trim).filter(|l| !l.is_empty());
    lines
        .clone()
        .rfind(is_error)
        .or_else(|| lines.next_back())
        .map(str::to_owned)
}

/// What the installer said last, to show it is still at work.
pub fn last_line(log: &str) -> Option<String> {
    log.lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .map(str::to_owned)
}

/// A marker that can't be read is left for `clear_marker`; nothing else
/// says which folder it meant.
pub fn read_marker(home: &Path) -> Option<Marker> {
    let path = home.join(MARKER);
    let bytes = std::fs::read(&path).ok()?;
    serde_json::from_slice(&bytes)
        .inspect_err(|e| warn!("{} is not valid, so it was ignored: {e}", path.display()))
        .ok()
}

pub fn write_marker(home: &Path, m: &Marker) -> anyhow::Result<()> {
    let path = home.join(MARKER);
    let bytes = serde_json::to_vec_pretty(m)?;
    crate::store::write_atomic(&path, &bytes)?;
    Ok(())
}

pub fn clear_marker(home: &Path) {
    let path = home.join(MARKER);
    if let Err(e) = std::fs::remove_file(&path)
        && e.kind() != io::ErrorKind::NotFound
    {
        warn!("could not remove {}: {e}", path.display());
    }
}

/// How the update `m` describes went, judged by a copy of version `me`.
pub fn resume(m: &Marker, me: Version, alive: bool, now_ms: i64) -> Resume {
    if Version::parse(&m.version).is_some_and(|wanted| me >= wanted) {
        return Resume::Updated;
    }
    if alive && !overdue(m, now_ms) {
        return Resume::Running;
    }
    Resume::Failed
}

/// Whether the update `m` describes has run longer than a build plausibly
/// takes.
pub fn overdue(m: &Marker, now_ms: i64) -> bool {
    now_ms.saturating_sub(m.started_ms) >= LONGEST_RUN.as_millis() as i64
}

/// Whether `folder` has a name that `new_folder` gives.
fn named_by_us(folder: &Path) -> bool {
    let name = folder.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let random = name.strip_prefix(PREFIX).unwrap_or("");
    random.len() == RANDOM && random.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Removes the download folders in `scratch` that no update can be using any
/// more, those last changed `age` ago or earlier. Each is up to a gigabyte, and
/// nothing else finds one that was left when the app was quit during a download
/// or while it removed the folder, or when another program held a file in it.
pub fn sweep(scratch: &Path, age: Duration) {
    let Ok(entries) = std::fs::read_dir(scratch) else {
        return;
    };
    for path in entries.flatten().map(|e| e.path()) {
        // A link isn't one, whatever its name.
        let old = std::fs::symlink_metadata(&path).is_ok_and(|m| {
            let changed = m.modified().ok().and_then(|t| t.elapsed().ok());
            m.is_dir() && changed.is_some_and(|ago| ago >= age)
        });
        if named_by_us(&path) && old && remove_folder(&path, None, Duration::ZERO) {
            info!(
                "updates: removed {}, left by an earlier one",
                path.display()
            );
        }
    }
}

/// Removes an update's download folder once its installer, `pid`, has
/// exited, waiting up to `wait` for that. Only folders `new_folder` names
/// are removed, whatever a marker says.
pub fn remove_folder(folder: &Path, pid: Option<u32>, wait: Duration) -> bool {
    if !named_by_us(folder) {
        warn!(
            "left {} alone: it isn't an update's download folder",
            folder.display()
        );
        return false;
    }
    let deadline = Instant::now() + wait;
    while pid.is_some_and(alive) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(500));
    }
    // Windows holds a file for a moment after the process using it ends.
    for attempt in 1..=5 {
        match std::fs::remove_dir_all(folder) {
            Ok(()) => return true,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return true,
            Err(e) if attempt == 5 => {
                warn!("could not remove {}: {e}", folder.display());
            }
            Err(_) => std::thread::sleep(Duration::from_secs(1)),
        }
    }
    false
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
