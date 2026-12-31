//! Pipes and sockets in a project's folder, which programs make for
//! themselves: no transfer takes one, and none waits for one. Whoever opens
//! a pipe waits until someone writes to it, which can be never.
#![cfg(unix)]

use crate::support::*;
use project_transfer::model::Direction;
use project_transfer::transfer;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::time::{Duration, Instant};

const LONGEST: Duration = Duration::from_secs(20);

/// A pipe at `at`. Who waits at it is let go after a while, so that a test
/// fails rather than wait with them.
fn pipe(at: &Path) {
    let path = std::ffi::CString::new(at.to_str().unwrap()).unwrap();
    // SAFETY: it reads the path, which ends with a zero.
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
    let at = at.to_path_buf();
    std::thread::spawn(move || {
        std::thread::sleep(LONGEST);
        let mut writes = std::fs::OpenOptions::new();
        writes.write(true).custom_flags(libc::O_NONBLOCK);
        let _ = writes.open(at);
    });
}

fn names(dir: &Path) -> Vec<String> {
    let all = std::fs::read_dir(dir).unwrap();
    let mut all: Vec<_> = all
        .map(|i| i.unwrap().file_name().into_string().unwrap())
        .collect();
    all.sort();
    all
}

#[tokio::test]
async fn a_pipe_and_a_socket_stay_where_they_are() {
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    write(&src, "plan.md", "one");
    write(&src, "run/log.txt", "log");
    pipe(&src.join("run/pipe"));
    let _socket = UnixListener::bind(src.join("run/socket")).unwrap();
    let p = a.add_project("Garden", &[("app", &src)]).await;
    let started = Instant::now();
    let (_, done) = push(&a, &b, p.id, false).await;
    assert!(started.elapsed() < LONGEST, "it waited at the pipe");
    assert_eq!((done.files, done.failures.len()), (2, 0));
    let dest = b.dev().join("app");
    assert_eq!(names(&dest.join("run")), ["log.txt"]);

    // Nor is one missing on the other computer, for a pull to remove it.
    let (preview, _) = pull(&a, &b, p.id).await;
    assert_eq!(preview.folders[0].plan.changes, []);
    assert_eq!(names(&src.join("run")), ["log.txt", "pipe", "socket"]);

    // It goes with its folder.
    pipe(&dest.join("run/pipe"));
    std::fs::remove_dir_all(src.join("run")).unwrap();
    let (_, done) = push(&a, &b, p.id, false).await;
    assert!(done.failures.is_empty());
    assert_eq!(names(&dest), ["plan.md"]);
}

/// It was a file as the two copies were compared.
#[tokio::test]
async fn a_file_that_became_a_pipe_fails_and_keeps_nobody_waiting() {
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    write(&src, "log", "");
    write(&src, "plan.md", "one");
    let p = a.add_project("Garden", &[("app", &src)]).await;
    let mut conn = a.open(&b).await;
    let req = a.request(&b, p.id, Direction::Push).await;
    let preview = transfer::prepare(&mut conn, &a.shared, req).await.unwrap();
    std::fs::remove_file(src.join("log")).unwrap();
    pipe(&src.join("log"));
    let started = Instant::now();
    let (tell, _) = tokio::sync::mpsc::unbounded_channel();
    let done = transfer::execute(&mut conn, &a.shared, preview, tell, Default::default());
    let done = done.await.unwrap();
    assert!(started.elapsed() < LONGEST, "it waited at the pipe");
    let failed: Vec<_> = done.failures.iter().map(|f| (&*f.rel, &*f.why)).collect();
    assert_eq!(failed, [("log", "It is no longer a file here.")]);
    assert_eq!(names(&b.dev().join("app")), ["plan.md"]);
}
