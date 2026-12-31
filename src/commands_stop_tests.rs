//! Stop has to reach all that a command started.

use super::tests::{HANGS, code, collect};
use super::*;
use std::sync::mpsc;
use std::time::Duration;
#[cfg(unix)]
use std::time::Instant;

/// Stops `line` once it said "up", and gives what still came of it. It has to
/// last longer than the test waits, so that only Stop can end it in time.
#[cfg(unix)]
fn stopped(line: &str) -> Vec<CommandOutput> {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    let running = run(line, dir.path(), &[], tx).unwrap();
    // Past anything a start-up file of the shell says on a busy computer.
    let up = |o: &CommandOutput| matches!(o, CommandOutput::Line { text, .. } if text == "up");
    while !up(&rx.recv_timeout(Duration::from_secs(HANGS)).unwrap()) {}
    running.stop();
    collect(&rx, HANGS)
}

#[cfg(unix)]
#[test]
fn stop_kills_children_too() {
    let got = stopped("echo up; sleep 300; echo unreachable");
    assert_eq!(code(&got), None, "{got:?}");
    assert!(!got.iter().any(|o| matches!(o, CommandOutput::Line { .. })));
}

/// One that goes on keeps the output open, and the run with it.
#[cfg(unix)]
#[test]
fn stop_ends_what_was_just_being_started() {
    let one = "while :; do sleep 300 & sleep 0.005; kill \\$!; done";
    let ten = format!("for i in 0 1 2 3 4 5 6 7 8 9; do sh -c \"{one}\" 2>/dev/null & done");
    for _ in 0..3 {
        let got = stopped(&format!("sh -c '{ten}; sleep 0.2; echo up; wait'"));
        assert_eq!(code(&got), None, "{got:?}");
    }
}

#[cfg(unix)]
#[test]
fn stop_works_while_a_background_child_holds_the_pipes() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    // It lasts longer than the test waits, so only Stop can end it in time.
    let running = run("sleep 300 & echo started", dir.path(), &[], tx).unwrap();
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(HANGS)),
        Ok(CommandOutput::Line { .. })
    ));
    // Until the shell itself is gone, which leaves the child with the pipes.
    let end = Instant::now() + Duration::from_secs(HANGS);
    // SAFETY: signal 0 only asks whether the process is there.
    while unsafe { libc::kill(running.pid as i32, 0) } == 0 {
        assert!(Instant::now() < end, "the shell never ended");
        std::thread::sleep(Duration::from_millis(10));
    }
    running.stop();
    let got = collect(&rx, HANGS);
    assert!(
        matches!(got.last(), Some(CommandOutput::Exited { .. })),
        "{got:?}"
    );
}

#[cfg(windows)]
#[test]
fn stop_ends_what_the_shell_started_on_windows() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    // ping is a child process holding the inherited stderr pipe, as a dev
    // server would; killing only PowerShell would leave it running. It lasts
    // longer than the test waits, so only Stop can end it in time.
    let line = "Write-Output started; ping -n 300 127.0.0.1 > $null";
    let running = run(line, dir.path(), &[], tx).unwrap();
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(HANGS)),
        Ok(CommandOutput::Line { .. })
    ));
    running.stop();
    let got = collect(&rx, HANGS);
    // Not a code, which would read as the command's own.
    assert_eq!(code(&got), None, "{got:?}");
}
