//! The pool of parked connections on its own, over in-memory pipes: caps,
//! replacing, keepalive, and noticing a guest that is gone.

use super::NetEvent;
use super::Shared;
use super::park::{Guest, IN_TOTAL, PER_GUEST, Parking};
use super::test_support::{addr, shared};
use crate::model::InstanceId;
use crate::protocol::{Parked as Signal, read_msg, write_msg};
use std::time::Duration;
use tokio::io::{AsyncReadExt, DuplexStream, duplex};

fn guest(paired: bool) -> Guest {
    let id = uuid::Uuid::new_v4();
    Guest {
        id,
        name: format!("Guest {}", &id.simple().to_string()[..4]),
        fingerprint: id.simple().to_string().repeat(2),
        paired,
    }
}

/// Parks a connection from `g` and returns the guest's end of it.
fn park(pool: &Parking, s: &Shared, g: &Guest) -> DuplexStream {
    let (near, far) = duplex(4096);
    let (pool, s, g) = (pool.clone(), s.clone(), g.clone());
    tokio::spawn(async move {
        pool.keep(&s, g, addr("10.0.2.15:50000"), Box::new(near))
            .await
    });
    far
}

/// Up to 20 seconds: longer than a guest has to answer, and over before the
/// next ping, which would find by itself a guest that should be gone by now.
async fn wait_for(what: &str, ok: impl Fn() -> bool) {
    let end = tokio::time::Instant::now() + Duration::from_secs(20);
    while !ok() {
        assert!(
            tokio::time::Instant::now() < end,
            "timed out waiting for {what}"
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

/// Whether this computer let go of the connection whose guest end this is,
/// before a ping it doesn't answer would end it.
async fn closed(far: &mut DuplexStream) -> bool {
    let mut byte = [0u8; 1];
    let read = tokio::time::timeout(Duration::from_secs(25), far.read(&mut byte)).await;
    matches!(read, Ok(Ok(0)))
}

#[tokio::test]
async fn a_guest_parking_one_too_many_replaces_its_oldest() {
    let dir = tempfile::tempdir().unwrap();
    let (s, mut events) = shared(dir.path());
    let g = guest(false);
    let mut oldest = park(&s.parked, &s, &g);
    wait_for("the first", || s.parked.count(g.id) == 1).await;
    let mut kept: Vec<DuplexStream> = (1..PER_GUEST).map(|_| park(&s.parked, &s, &g)).collect();
    wait_for("the rest", || s.parked.count(g.id) == PER_GUEST).await;
    kept.push(park(&s.parked, &s, &g));
    assert!(closed(&mut oldest).await, "the oldest is let go");
    assert_eq!(s.parked.count(g.id), PER_GUEST);
    // Each one parked lists the guest by name.
    let first = events.recv().await;
    assert!(
        matches!(&first, Some(NetEvent::Parked { id, name }) if *id == g.id && *name == g.name),
        "{first:?}"
    );
}

#[tokio::test]
async fn strangers_park_only_so_many_and_make_way_for_paired_guests() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _events) = shared(dir.path());
    let mut strangers = Vec::new();
    for _ in 0..IN_TOTAL {
        let g = guest(false);
        strangers.push(park(&s.parked, &s, &g));
        wait_for("a stranger", || s.parked.count(g.id) == 1).await;
    }
    let late = guest(false);
    assert!(!s.parked.room_for(&late));
    let mut turned_away = park(&s.parked, &s, &late);
    assert!(closed(&mut turned_away).await);
    assert_eq!(s.parked.count(late.id), 0);
    // A paired guest takes the place of the stranger parked longest.
    let friend = guest(true);
    assert!(s.parked.room_for(&friend));
    let _kept = park(&s.parked, &s, &friend);
    wait_for("the paired guest", || s.parked.count(friend.id) == 1).await;
    assert!(closed(&mut strangers[0]).await);
    // Paired guests don't push each other out.
    let mut friends = Vec::new();
    for _ in 1..IN_TOTAL {
        let g = guest(true);
        friends.push(park(&s.parked, &s, &g));
        wait_for("a paired guest", || s.parked.count(g.id) == 1).await;
    }
    assert!(!s.parked.room_for(&guest(true)));
}

#[tokio::test]
async fn holding_one_takes_the_guests_keys_too() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _events) = shared(dir.path());
    let g = guest(true);
    let _far = park(&s.parked, &s, &g);
    wait_for("it", || s.parked.count(g.id) == 1).await;
    assert!(s.parked.holds(g.id, &g.fingerprint));
    assert!(!s.parked.holds(g.id, &"ab".repeat(48)));
    assert!(!s.parked.holds(InstanceId::new_v4(), &g.fingerprint));
}

/// The clock is paused, so the half-minute pings come at once.
#[tokio::test(start_paused = true)]
async fn the_host_pings_and_lets_go_of_a_guest_that_stops_answering() {
    let dir = tempfile::tempdir().unwrap();
    let (s, mut events) = shared(dir.path());
    let g = guest(true);
    let mut far = park(&s.parked, &s, &g);
    for _ in 0..2 {
        let ping: Signal = read_msg(&mut far).await.unwrap();
        assert_eq!(ping, Signal::Ping);
        write_msg(&mut far, &Signal::Here).await.unwrap();
    }
    assert_eq!(s.parked.count(g.id), 1);
    let ping: Signal = read_msg(&mut far).await.unwrap();
    assert_eq!(ping, Signal::Ping);
    // No answer: let go, and after a while no longer listed.
    wait_for("it to be let go", || s.parked.count(g.id) == 0).await;
    loop {
        match events.recv().await {
            Some(NetEvent::Unparked(id)) => break assert_eq!(id, g.id),
            Some(_) => {}
            None => panic!("never listed as gone"),
        }
    }
}

#[tokio::test]
async fn a_guest_that_closes_its_end_is_let_go_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _events) = shared(dir.path());
    let g = guest(true);
    let far = park(&s.parked, &s, &g);
    wait_for("it", || s.parked.count(g.id) == 1).await;
    drop(far);
    wait_for("it to be let go", || s.parked.count(g.id) == 0).await;
}

#[tokio::test]
async fn a_strangers_keys_park_only_so_many_whatever_ids_it_claims() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _events) = shared(dir.path());
    let first = guest(false);
    let mut oldest = park(&s.parked, &s, &first);
    wait_for("the first", || s.parked.count(first.id) == 1).await;
    let mut ends = Vec::new();
    let others: Vec<Guest> = (0..PER_GUEST)
        .map(|_| Guest {
            id: uuid::Uuid::new_v4(),
            ..first.clone()
        })
        .collect();
    for g in &others {
        ends.push(park(&s.parked, &s, g));
        wait_for("the next", || s.parked.count(g.id) == 1).await;
    }
    let all = std::iter::once(&first).chain(&others);
    assert_eq!(all.map(|g| s.parked.count(g.id)).sum::<usize>(), PER_GUEST);
    assert!(closed(&mut oldest).await, "the oldest made way");
}

/// Answers the call that comes through `far`, as a guest does.
fn answer(mut far: DuplexStream) -> tokio::task::JoinHandle<DuplexStream> {
    tokio::spawn(async move {
        let signal: Signal = read_msg(&mut far).await.unwrap();
        assert_eq!(signal, Signal::Call);
        write_msg(&mut far, &Signal::Here).await.unwrap();
        far
    })
}

#[tokio::test]
async fn a_call_back_that_finds_none_left_waits_for_the_guest_to_park_again() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _events) = shared(dir.path());
    let g = guest(true);
    let _first = answer(park(&s.parked, &s, &g));
    wait_for("it", || s.parked.count(g.id) == 1).await;
    assert!(s.parked.take(&s, g.id, None).await.is_some());
    let (pool, s2, id) = (s.parked.clone(), s.clone(), g.id);
    let call = tokio::spawn(async move { pool.take(&s2, id, None).await.is_some() });
    tokio::time::sleep(Duration::from_millis(300)).await;
    let _next = answer(park(&s.parked, &s, &g));
    assert!(call.await.unwrap(), "it took the one parked since");
    // One that never parked here gets none, at once.
    let started = tokio::time::Instant::now();
    assert!(
        s.parked
            .take(&s, uuid::Uuid::new_v4(), None)
            .await
            .is_none()
    );
    assert!(started.elapsed() < Duration::from_millis(500));
}

#[tokio::test(start_paused = true)]
async fn a_guest_that_leaves_a_call_unanswered_has_its_others_let_go_too() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _events) = shared(dir.path());
    let g = guest(true);
    let mut ends: Vec<DuplexStream> = (0..PER_GUEST).map(|_| park(&s.parked, &s, &g)).collect();
    wait_for("all", || s.parked.count(g.id) == PER_GUEST).await;
    assert!(s.parked.take(&s, g.id, None).await.is_none());
    assert_eq!(s.parked.count(g.id), 0);
    // Only the newest was called; the older one is let go untried.
    for (i, end) in ends.iter_mut().enumerate() {
        let mut rest = Vec::new();
        let read = tokio::time::timeout(Duration::from_secs(5), end.read_to_end(&mut rest)).await;
        assert!(matches!(read, Ok(Ok(_))), "let go");
        assert_eq!(rest.is_empty(), i + 1 < PER_GUEST, "called: {rest:?}");
    }
}
