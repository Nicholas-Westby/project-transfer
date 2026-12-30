//! Reading a file part, against pretend computers over in-memory pipes.

use super::*;
use crate::net::test_support::{answering, studio};
use crate::protocol::{read_msg, write_msg};
use tokio::io::{AsyncWriteExt, duplex};

const AT: At<'static> = At {
    project: uuid::Uuid::from_u128(1),
    folder: uuid::Uuid::from_u128(2),
    rel: "notes.txt",
};

async fn read(conn: &mut Connection, max: u64) -> Result<FilePart, PartError> {
    conn.read_part(AT, max).await
}

fn json(answer: Response) -> serde_json::Value {
    serde_json::to_value(answer).unwrap()
}

#[tokio::test]
async fn the_part_and_the_whole_size_arrive() {
    let (ours, mut theirs) = duplex(64 * 1024);
    tokio::spawn(async move {
        let _: Request = read_msg(&mut theirs).await.unwrap();
        let part = Response::FilePart {
            size: 18,
            mtime_ms: 7,
            len: 4,
        };
        write_msg(&mut theirs, &part).await.unwrap();
        theirs.write_all(b"line").await.unwrap();
    });
    let part = read(&mut studio(ours), 4).await.unwrap();
    assert_eq!((part.size, part.mtime_ms), (18, 7));
    assert_eq!(part.bytes, b"line");
}

#[tokio::test]
async fn an_older_version_hangs_up_and_is_named_as_such() {
    let (ours, mut theirs) = duplex(64 * 1024);
    tokio::spawn(async move {
        // It can't parse the request, so it ends the session.
        let _: serde_json::Value = read_msg(&mut theirs).await.unwrap();
    });
    let err = read(&mut studio(ours), 4).await.unwrap_err();
    assert!(matches!(err, PartError::Unanswered), "{err:?}");
    assert!(err.sentence("Studio").contains("older version"));
}

#[tokio::test(start_paused = true)]
async fn a_computer_that_stops_answering_is_given_up_on() {
    let (ours, mut theirs) = duplex(64 * 1024);
    tokio::spawn(async move {
        let _: Request = read_msg(&mut theirs).await.unwrap();
        // It keeps the connection open and never answers.
        std::future::pending::<()>().await;
    });
    let err = read(&mut studio(ours), 4).await.unwrap_err();
    assert!(matches!(err, PartError::TimedOut), "{err:?}");
    assert!(err.sentence("Studio").contains("stopped answering"));
}

#[tokio::test]
async fn an_oversized_answer_is_not_read() {
    let (ours, mut theirs) = duplex(64 * 1024);
    tokio::spawn(async move {
        let _: Request = read_msg(&mut theirs).await.unwrap();
        // Announces a megabyte of answer, which no header needs.
        theirs.write_all(&1_000_000u32.to_be_bytes()).await.unwrap();
    });
    let err = read(&mut studio(ours), 4).await.unwrap_err();
    let PartError::Failed(e) = &err else {
        panic!("expected a failure, got {err:?}");
    };
    assert!(e.to_string().contains("64 KiB"), "{e}");
}

#[tokio::test]
async fn a_refusal_is_passed_on_as_worded() {
    let (ours, mut theirs) = duplex(64 * 1024);
    tokio::spawn(async move {
        let _: Request = read_msg(&mut theirs).await.unwrap();
        let no = Response::Refused {
            reason: "Studio doesn't let this computer pull from it.".into(),
        };
        write_msg(&mut theirs, &no).await.unwrap();
    });
    let err = read(&mut studio(ours), 4).await.unwrap_err();
    assert_eq!(
        err.sentence("Studio"),
        "Studio doesn't let this computer pull from it."
    );
}

#[tokio::test]
async fn more_than_was_asked_for_is_not_read() {
    let (ours, mut theirs) = duplex(64 * 1024);
    tokio::spawn(async move {
        let _: Request = read_msg(&mut theirs).await.unwrap();
        let part = Response::FilePart {
            size: 100,
            mtime_ms: 0,
            len: 50,
        };
        write_msg(&mut theirs, &part).await.unwrap();
    });
    let err = read(&mut studio(ours), 4).await.unwrap_err();
    assert!(matches!(err, PartError::Failed(_)), "{err:?}");
}

/// What Studio answers for a part of `file`, whose time is `mtime_ms`.
fn part_of(file: &[u8], asked: &Request, mtime_ms: i64) -> (serde_json::Value, Vec<u8>) {
    let Request::ReadFile { from, max, .. } = asked else {
        panic!("asked for {asked:?}");
    };
    let (from, size) = (*from as usize, file.len());
    let len = (size - from).min(*max as usize).min(MAX_PART as usize);
    let part = Response::FilePart {
        size: size as u64,
        mtime_ms,
        len: len as u64,
    };
    (json(part), file[from..from + len].to_vec())
}

#[tokio::test]
async fn all_of_a_file_comes_in_parts() {
    let file: Vec<u8> = (0..MAX_PART * 5 / 2).map(|i| (i / 1_000) as u8).collect();
    let sent = file.clone();
    let mut conn = answering(move |asked| part_of(&sent, &asked, 7));
    let mut part = read(&mut conn, MAX_PART).await.unwrap();
    assert_eq!(part.bytes.len() as u64, MAX_PART);
    conn.read_rest(AT, &mut part).await.unwrap();
    assert!(part.bytes == file, "put together in order");
}

/// Two halves of different pictures are none.
#[tokio::test]
async fn a_file_that_changes_while_it_is_read_is_not_put_together() {
    let file = vec![1; MAX_PART as usize + 10];
    let sent = file.clone();
    let mut parts = 0;
    let mut conn = answering(move |asked| {
        parts += 1;
        part_of(&sent, &asked, parts)
    });
    let mut part = read(&mut conn, MAX_PART).await.unwrap();
    let err = conn.read_rest(AT, &mut part).await.unwrap_err();
    assert!(matches!(err, PartError::Changed), "{err:?}");
    assert!(err.sentence("Studio").contains("changed while it was read"));
    // One that says there is more and sends none would be asked forever.
    let size = file.len() as u64;
    let nothing = move |_| {
        let part = Response::FilePart {
            size,
            mtime_ms: 1,
            len: 0,
        };
        (json(part), Vec::new())
    };
    let mut part = FilePart {
        size,
        mtime_ms: 1,
        bytes: vec![1; MAX_PART as usize],
    };
    let err = answering(nothing).read_rest(AT, &mut part).await;
    assert!(matches!(err, Err(PartError::Changed)), "{err:?}");
}

#[tokio::test]
async fn a_still_comes_with_its_size_unless_that_makes_no_sense() {
    let still = |sides, len: u64, bytes: &'static [u8]| {
        answering(move |asked| {
            assert_eq!(asked.kind(), "ReadStill");
            let still = Response::Still {
                sides,
                cut_short: true,
                len,
            };
            (json(still), bytes.to_vec())
        })
    };
    let got = still(Some([1920, 1080]), 3, b"PNG").read_still(AT).await;
    let want = StillPart {
        sides: Some([1920, 1080]),
        cut_short: true,
        png: b"PNG".to_vec(),
    };
    assert_eq!(got.unwrap(), Some(want));
    for odd in [[0, 5], [5, u32::MAX]] {
        let got = still(Some(odd), 3, b"PNG").read_still(AT).await.unwrap();
        assert_eq!(got.unwrap().sides, None, "{odd:?}");
    }
    let none = still(None, 0, b"").read_still(AT).await.unwrap();
    assert_eq!(none, None);
    let huge = still(None, MAX_PART + 1, b"").read_still(AT).await;
    assert!(matches!(huge, Err(PartError::Failed(_))), "{huge:?}");
}

#[tokio::test]
async fn an_older_version_is_known_by_what_it_does_not_say() {
    let allows = crate::model::Permissions::default();
    let older = serde_json::json!({"Status": {"allows": allows, "projects": []}});
    let mut conn = answering(move |_| (older.clone(), Vec::new()));
    assert!(!conn.shows_pictures().await.unwrap());
}
