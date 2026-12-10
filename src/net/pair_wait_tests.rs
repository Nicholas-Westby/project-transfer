//! How long a pairing waits for each person, on tokio's paused clock over a
//! stream in memory, so the clock moves only while everything waits on a
//! timer (the tests sleep rather than jump the clock, so the other side has
//! run by the time each one looks): a request goes unanswered after two minutes unless the person
//! here asks for more time, and the person on the other computer may take
//! longer than that.

use super::NetEvent;
use super::hello_tests::{answer, hello};
use super::pair_deadline::{Deadline, OTHER_WAIT, PAIR_WAIT};
use super::test_support::shared;
use crate::identity::{commitment, hex, nonce};
use crate::model::Permissions;
use crate::protocol::{Request, Response, read_msg, write_msg};
use std::time::Duration;
use tokio::io::DuplexStream;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::oneshot::Sender;
use tokio::time::sleep;

type Reply = Sender<Option<Permissions>>;

/// Asks `s` to pair until its user is asked; returns the caller's end, the
/// user's answer and the time the user has.
async fn asked(
    s: &super::Shared,
    rx: &mut UnboundedReceiver<NetEvent>,
) -> (DuplexStream, Reply, Deadline) {
    let mut client = answer(s, "10.0.0.9:50000");
    hello(&mut client, uuid::Uuid::new_v4(), &["10.0.0.9"], None).await;
    let mine = nonce();
    let commit = Request::PairCommit {
        commitment: commitment(&mine),
        requested: Permissions::default(),
        offered: Permissions::default(),
    };
    write_msg(&mut client, &commit).await.unwrap();
    let _nonce: Response = read_msg(&mut client).await.unwrap();
    let reveal = Request::PairReveal { nonce: hex(&mine) };
    write_msg(&mut client, &reveal).await.unwrap();
    loop {
        if let Some(NetEvent::PairPrompt {
            reply, deadline, ..
        }) = rx.recv().await
        {
            return (client, reply, deadline);
        }
    }
}

/// What the caller hears after the answer.
async fn result(client: &mut DuplexStream) -> bool {
    match read_msg::<_, Response>(client).await.unwrap() {
        Response::PairResult { accepted, .. } => accepted,
        other => panic!("{other:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn a_request_nobody_answers_ends_after_two_minutes() {
    let dir = tempfile::tempdir().unwrap();
    let (s, mut rx) = shared(dir.path());
    let (mut client, reply, _deadline) = asked(&s, &mut rx).await;
    assert!(!result(&mut client).await, "declined when the time is up");
    assert!(reply.is_closed());
    let ended = loop {
        if let Some(NetEvent::PairEnded { reason, .. }) = rx.recv().await {
            break reason;
        }
    };
    assert!(ended.contains("expired without an answer"), "{ended}");
}

#[tokio::test(start_paused = true)]
async fn more_time_lets_the_answer_come_later() {
    let dir = tempfile::tempdir().unwrap();
    let (s, mut rx) = shared(dir.path());
    let (mut client, reply, deadline) = asked(&s, &mut rx).await;
    sleep(PAIR_WAIT - Duration::from_secs(10)).await;
    deadline.extend();
    sleep(PAIR_WAIT).await;
    assert!(!reply.is_closed(), "still waiting after 3:50");
    reply.send(Some(Permissions::default())).unwrap();
    assert!(result(&mut client).await);
}

#[tokio::test(start_paused = true)]
async fn the_other_computers_user_may_take_longer_than_two_minutes() {
    let dir = tempfile::tempdir().unwrap();
    let (s, mut rx) = shared(dir.path());
    let (mut client, reply, _deadline) = asked(&s, &mut rx).await;
    reply.send(Some(Permissions::default())).unwrap();
    assert!(result(&mut client).await);
    sleep(Duration::from_secs(10 * 60)).await;
    write_msg(&mut client, &Request::PairFinal { confirmed: true })
        .await
        .unwrap();
    let done: Response = read_msg(&mut client).await.unwrap();
    assert_eq!(done, Response::Ok);
    assert_eq!(s.peers.read().await.len(), 1);
}

#[tokio::test(start_paused = true)]
async fn the_wait_for_the_other_computers_user_still_ends() {
    let dir = tempfile::tempdir().unwrap();
    let (s, mut rx) = shared(dir.path());
    let (mut client, reply, _deadline) = asked(&s, &mut rx).await;
    reply.send(Some(Permissions::default())).unwrap();
    assert!(result(&mut client).await);
    let ended = loop {
        if let Some(NetEvent::PairEnded { reason, .. }) = rx.recv().await {
            break reason;
        }
    };
    assert!(ended.contains("within 30 minutes"), "{ended}");
    let _ = OTHER_WAIT;
    assert!(s.peers.read().await.is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_deadline_moved_on_ends_later() {
    let d = Deadline::new();
    sleep(Duration::from_secs(110)).await;
    d.extend();
    assert_eq!(d.left(), Duration::from_secs(130));
    let passed = tokio::time::timeout(Duration::from_secs(129), d.passed()).await;
    assert!(passed.is_err(), "not before its end");
    let passed = tokio::time::timeout(Duration::from_secs(2), d.passed()).await;
    assert!(passed.is_ok());
}
