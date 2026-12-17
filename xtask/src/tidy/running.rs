//! Which programs run from target/. Cargo lets go of its locks before it
//! runs what it built, so tests and `cargo run` show only here.

use std::path::{Path, PathBuf};

/// The name of a program running from `target`, if one is. xtask is left
/// out: it runs from there itself, and tidying leaves it alone.
pub fn from(target: &Path) -> Option<String> {
    // Systems name a running program by its path with links resolved.
    let target = target.canonicalize().ok()?;
    let xtask = format!("xtask{}", std::env::consts::EXE_SUFFIX);
    programs(&target)
        .into_iter()
        .filter(|program| program.starts_with(&target))
        .filter_map(|program| Some(program.file_name()?.to_string_lossy().into_owned()))
        .find(|name| *name != xtask)
}

/// Each process's program, which Linux shows as the link /proc/<id>/exe.
/// Other users' can't be read, and are no business of this folder's.
#[cfg(target_os = "linux")]
fn programs(_target: &Path) -> Vec<PathBuf> {
    let Ok(processes) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    processes
        .flatten()
        .filter_map(|process| std::fs::read_link(process.path().join("exe")).ok())
        .collect()
}

#[cfg(target_os = "macos")]
fn programs(_target: &Path) -> Vec<PathBuf> {
    use std::ffi::{OsStr, c_int};
    use std::os::unix::ffi::OsStrExt;

    let mut ids: Vec<c_int> = vec![0; 1 << 16];
    let room = std::mem::size_of_val(&ids[..]) as c_int;
    // SAFETY: `room` is the size of `ids` in bytes.
    let found = unsafe { libc::proc_listallpids(ids.as_mut_ptr().cast(), room) };
    ids.truncate(found.max(0) as usize);
    let mut path = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    ids.into_iter()
        .filter_map(|id| {
            let room = path.len() as u32;
            // SAFETY: `room` is the size of `path`. The length comes back,
            // or nothing above zero for a process that can't be looked at.
            let len = unsafe { libc::proc_pidpath(id, path.as_mut_ptr().cast(), room) };
            let path = path.get(..usize::try_from(len).ok()?)?;
            (!path.is_empty()).then(|| PathBuf::from(OsStr::from_bytes(path)))
        })
        .collect()
}

/// Windows lets no one write to a program while it runs, so the programs in
/// `target` that can't be opened for writing are the ones running.
#[cfg(windows)]
fn programs(target: &Path) -> Vec<PathBuf> {
    let (mut running, mut waiting) = (Vec::new(), vec![target.to_path_buf()]);
    while let Some(dir) = waiting.pop() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                waiting.push(path);
            } else if path.extension().is_some_and(|e| e == "exe")
                && std::fs::OpenOptions::new().write(true).open(&path).is_err()
            {
                running.push(path);
            }
        }
    }
    running
}

/// Elsewhere only cargo's locks are asked.
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn programs(_target: &Path) -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::ErrorKind;
    use std::process::{Command, Stdio};
    use std::time::Duration;

    /// What the copy of this test program in the test below runs: it waits
    /// for its input to end.
    #[test]
    #[ignore = "a_program_running_from_target_is_found runs it"]
    fn waits_for_its_input_to_end() {
        std::io::stdin().read_line(&mut String::new()).unwrap();
    }

    #[test]
    fn a_program_running_from_target_is_found() {
        let target = tempfile::tempdir().unwrap();
        let exe = if cfg!(windows) { ".exe" } else { "" };
        let this = std::env::current_exe().unwrap();
        let test = target.path().join(format!("xtask_test{exe}"));
        let xtask = target.path().join(format!("xtask{exe}"));
        std::fs::copy(&this, &test).unwrap();
        std::fs::copy(&this, &xtask).unwrap();
        let start = |program: &Path| {
            let mut command = Command::new(program);
            command
                .args(["--ignored", "--exact"])
                .arg("tidy::running::tests::waits_for_its_input_to_end")
                .stdin(Stdio::piped())
                .stdout(Stdio::null());
            // A program another test started while this one copied its own
            // holds the copy open for writing until it runs: Linux then
            // says the file is busy, for a moment.
            let mut tries = 0;
            loop {
                match command.spawn() {
                    Err(e) if e.kind() == ErrorKind::ExecutableFileBusy && tries < 200 => {
                        tries += 1;
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    started => return started.unwrap(),
                }
            }
        };
        assert_eq!(from(target.path()), None);
        let mut tidying = start(&xtask);
        assert_eq!(from(target.path()), None);
        let mut testing = start(&test);
        assert_eq!(from(target.path()), Some(format!("xtask_test{exe}")));
        // `wait` closes its input first, which ends it.
        assert!(testing.wait().unwrap().success());
        assert!(tidying.wait().unwrap().success());
        assert_eq!(from(target.path()), None);
    }
}
