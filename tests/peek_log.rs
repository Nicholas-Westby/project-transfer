//! A file the viewer asks for is logged on the computer that has it, also
//! where that computer refuses it.
//!
//! Alone in its binary: tracing keeps whether a log line is wanted from the
//! first thread that reaches it, so a parallel test that reaches the same
//! line without capturing the log would decide it for this one.

mod support;

use project_transfer::net::{At, FilePart};
use std::sync::{Arc, Mutex};
use support::*;

/// What this thread logs while the guard lives. A tokio test runs on one
/// thread, so both computers log here.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn a_read_is_logged_once_where_the_file_is_and_so_is_a_refused_one() {
    let log = Log::default();
    let sink = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || sink.clone())
        .with_ansi(false)
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let (a, b) = pair_full().await;
    let theirs = b.project_dir("app");
    write(&theirs, "notes.txt", "line one");
    let p = b.add_project("Garden", &[("app", &theirs)]).await;
    let mut conn = a.open(&b).await;
    let of = |rel| At {
        project: p.id,
        folder: p.folders[0].id,
        rel,
    };
    let said = || String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(conn.read_part(of("missing.txt"), 4).await.is_err());
    let want = "could not look at \"missing.txt\": \"missing.txt\" is not a file on ";
    assert!(said().contains(want), "{}", said());
    // Wherever it starts: one that leaves out the first byte is a look too.
    let mut rest = FilePart {
        size: 8,
        mtime_ms: conn.read_part(of("notes.txt"), 0).await.unwrap().mtime_ms,
        bytes: b"l".to_vec(),
    };
    conn.read_rest(of("notes.txt"), &mut rest).await.unwrap();
    assert_eq!(rest.bytes, b"line one");
    let looked = || said().matches("looked at \"notes.txt\"").count();
    assert_eq!(looked(), 1, "{}", said());
    // The next look at it is one more, also on the same connection.
    conn.read_part(of("notes.txt"), 4).await.unwrap();
    assert_eq!(looked(), 2, "{}", said());
}
