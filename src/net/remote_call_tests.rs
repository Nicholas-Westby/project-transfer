//! Following a run, against pretend computers over in-memory pipes.

use super::*;
use crate::net::Place;
use crate::net::test_support::addr;
use crate::protocol::{read_msg, write_msg};
use tokio::io::{AsyncWriteExt, DuplexStream, duplex};

/// A connection to a paired computer called Studio, over `stream`.
fn studio(stream: DuplexStream) -> Connection {
    Connection {
        stream: Box::new(stream),
        addr: addr("10.20.30.1:47820"),
        via: None,
        called_back: false,
        peer_id: uuid::Uuid::new_v4(),
        peer_name: "Studio".into(),
        peer_fingerprint: "ab".repeat(48),
        peer_os: None,
    }
}

type Lines = Vec<(bool, String)>;

fn a_run() -> RunOf {
    let id = uuid::Uuid::from_u128(1);
    RunOf {
        project: id,
        command: id,
        chain: None,
        inputs: vec![],
    }
}

/// Asks Studio, which answers with `answers`, for a run.
async fn told(answers: Vec<Response>) -> (anyhow::Result<Option<i32>>, Vec<RunEvent>) {
    let (ours, mut theirs) = duplex(64 * 1024);
    tokio::spawn(async move {
        let asked: Request = read_msg(&mut theirs).await.unwrap();
        assert!(matches!(asked, Request::RunRemote { .. }), "{asked:?}");
        for a in &answers {
            write_msg(&mut theirs, a).await.unwrap();
        }
        // It keeps the connection open, as a computer does that has more
        // to send.
        std::future::pending::<()>().await;
    });
    let mut events = Vec::new();
    let ended = studio(ours)
        .follow_run(&a_run(), &[], |e| events.push(e))
        .await;
    (ended, events)
}

/// The same, with only what the command printed.
async fn followed(answers: Vec<Response>) -> (anyhow::Result<Option<i32>>, Lines) {
    let (ended, events) = told(answers).await;
    let printed = events.into_iter().filter_map(|e| match e {
        RunEvent::Printed(p) => Some((p.stderr, p.text)),
        _ => None,
    });
    (ended, printed.collect())
}

fn line(stderr: bool, text: impl Into<String>) -> Response {
    let (text, open) = (text.into(), false);
    Response::RemoteLine { stderr, text, open }
}

/// What a program is told of a run rests on both: whether the command
/// ever started, and which pieces are one line.
#[tokio::test]
async fn a_run_says_when_it_started_and_which_text_its_line_goes_on_after() {
    let piece = |text: &str, open| Response::RemoteLine {
        stderr: false,
        text: text.into(),
        open,
    };
    let answers = vec![
        Response::RemoteStarted,
        piece("aaa", true),
        piece("bbb", false),
        Response::RemoteExit { code: Some(0) },
    ];
    let (ended, events) = told(answers).await;
    assert_eq!(ended.unwrap(), Some(0));
    let printed = |text: &str, open| {
        RunEvent::Printed(Printed {
            stderr: false,
            text: text.into(),
            open,
        })
    };
    // Asked as soon as the request is out, whatever the answer.
    let want = [
        RunEvent::Asked,
        RunEvent::Started,
        printed("aaa", true),
        printed("bbb", false),
    ];
    assert_eq!(events, want);
}

#[tokio::test]
async fn what_the_command_prints_arrives_in_order_with_its_exit_code() {
    let answers = vec![
        line(false, "one"),
        line(true, "careful"),
        Response::RemoteExit { code: Some(3) },
    ];
    let (ended, printed) = followed(answers).await;
    assert_eq!(ended.unwrap(), Some(3));
    let want = [(false, "one".to_string()), (true, "careful".to_string())];
    assert_eq!(printed, want);
}

/// A computer cuts its lines at `MAX_LINE` bytes. Bytes that aren't text
/// and characters JSON spells out make the longest ones on the wire.
#[tokio::test]
async fn the_longest_lines_a_command_prints_arrive_whole() {
    let marks = "\u{fffd}".repeat(MAX_LINE);
    let bells = "\u{7}".repeat(MAX_LINE);
    let answers = vec![
        line(false, marks.clone()),
        line(false, bells.clone()),
        Response::RemoteExit { code: Some(0) },
    ];
    let (ended, printed) = followed(answers).await;
    assert_eq!(ended.unwrap(), Some(0));
    assert_eq!(printed.len(), 2);
    assert!(printed[0].1 == marks && printed[1].1 == bells);
}

/// Paired is not trusted with this computer's memory: it keeps of a line
/// no more than a command's line can be.
#[tokio::test]
async fn a_line_longer_than_a_command_prints_is_cut_between_characters() {
    // One byte, then two-byte characters, so the limit falls inside one.
    let long = format!("a{}", "é".repeat(LINE_ROOM / 2 + 100));
    assert!(long.len() > LINE_ROOM);
    let answers = vec![
        line(false, long.clone()),
        Response::RemoteExit { code: None },
    ];
    let (ended, printed) = followed(answers).await;
    assert_eq!(ended.unwrap(), None);
    let kept = &printed[0].1;
    assert_eq!(kept.len(), LINE_ROOM - 1);
    assert!(long.starts_with(kept.as_str()));
}

#[tokio::test]
async fn more_at_once_than_a_line_can_be_is_not_read() {
    let (ours, mut theirs) = duplex(64 * 1024);
    tokio::spawn(async move {
        let _: Request = read_msg(&mut theirs).await.unwrap();
        // Announces more than any line, then sends as much as it is let.
        let len = FRAME_ROOM + 1;
        theirs.write_all(&len.to_be_bytes()).await.unwrap();
        let _ = theirs.write_all(&vec![b'x'; len as usize]).await;
    });
    let mut lines = 0;
    let mut conn = studio(ours);
    let printed = |e| lines += usize::from(matches!(e, RunEvent::Printed(_)));
    let ended = conn.follow_run(&a_run(), &[], printed).await;
    let err = ended.unwrap_err();
    assert_eq!(
        err.to_string(),
        "Studio sent more at once than a line of output can be, so the run was given up. \
         Update Project Transfer on both computers, then try again."
    );
    assert_eq!(Place::of(&err), Place::Peer);
    assert_eq!(lines, 0);
}

#[tokio::test]
async fn a_refusal_ends_the_run_in_the_other_computers_words() {
    let refused = Response::Refused {
        reason: "Studio doesn't run that command for this computer.".into(),
    };
    let (ended, printed) = followed(vec![line(false, "one"), refused]).await;
    let err = ended.unwrap_err();
    assert_eq!(
        err.to_string(),
        "Studio doesn't run that command for this computer."
    );
    assert_eq!(printed.len(), 1);
}

#[tokio::test]
async fn an_answer_that_is_no_part_of_a_run_ends_it() {
    let (ended, _) = followed(vec![Response::Ok]).await;
    let err = ended.unwrap_err().to_string();
    assert!(
        err.starts_with("Studio answered the run with something else."),
        "{err}"
    );
}
