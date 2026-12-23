//! Cargo's lock while other tests start programs.

use super::*;
use std::time::{Duration, Instant};

/// `check_idle` for a test in whose target folder no cargo builds. A test
/// beside it that starts a program hands the new process every file this
/// one has open, until it becomes that program. Cargo's lock is among them
/// if `check_idle` has it open at that moment, and is then held a little
/// longer than its `File` lives: the next look would find cargo building.
/// Tidy itself does one thing at a time and never meets this.
pub(super) fn idle(target: &Path, builds: &[Builds]) -> Result<()> {
    // Time enough for a busy computer to start a program. Only a lock that
    // is really held lasts longer, and that still fails the test.
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        match check_idle(target, builds) {
            Err(e) if e.to_string().contains("cargo is building") && Instant::now() < end => {
                std::thread::sleep(Duration::from_millis(5));
            }
            other => return other,
        }
    }
}

#[cfg(unix)]
#[test]
fn a_lock_that_a_starting_program_still_holds_is_waited_out() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let target = tempfile::tempdir().unwrap();
    let debug = lock_in(target.path(), "debug");
    let builds = build_folders(target.path());
    // Found right after the lock, so one look follows the other closely.
    std::os::unix::fs::symlink(target.path(), debug.join("deps")).unwrap();
    // A program that is long in starting: it is at the end of a long PATH,
    // which the new process goes through with this one's files still open.
    let path = format!("{}/usr/bin:/bin", "/nowhere:".repeat(4000));
    let ended = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            for _ in 0..30 {
                let start = std::process::Command::new("true")
                    .env("PATH", &path)
                    .status();
                assert!(start.is_ok_and(|s| s.success()));
            }
            ended.store(true, Ordering::Relaxed);
        });
        let mut looks = 0u32;
        while !ended.load(Ordering::Relaxed) {
            let error = idle(target.path(), &builds).unwrap_err().to_string();
            if !error.contains("symbolic link") {
                ended.store(true, Ordering::Relaxed);
                panic!("after {looks} looks: {error}");
            }
            looks += 1;
        }
        assert!(looks > 0);
    });
}
