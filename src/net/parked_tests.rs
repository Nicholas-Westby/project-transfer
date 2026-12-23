//! Calling back through parked connections, over real connections on
//! 127.0.0.1. The guest listens nowhere, as behind NAT with no port
//! forwarded, so a parked connection is the only way the host reaches it.

use super::park::PER_GUEST;
use super::test_support::shared;
use super::{Connection, NetEvent, Parker, Shared, pair_finish, pair_start, serve};
use crate::model::{InstanceId, Peer, Permissions};
use crate::protocol::{Request, Response};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;

const ALL: Permissions = Permissions {
    may_push_to_me: true,
    may_pull_from_me: true,
};

struct Computer {
    s: Shared,
    id: InstanceId,
    /// (id, listed) for each `Parked` and `Unparked`.
    parked: Arc<Mutex<Vec<(InstanceId, bool)>>>,
    _dir: tempfile::TempDir,
}

/// A computer called `name` that says yes to every pairing prompt.
async fn computer(name: &str) -> Computer {
    let dir = tempfile::tempdir().unwrap();
    let (s, mut events) = shared(dir.path());
    s.settings.write().await.name = name.into();
    let parked = Arc::new(Mutex::new(Vec::new()));
    let seen = parked.clone();
    tokio::spawn(async move {
        while let Some(ev) = events.recv().await {
            match ev {
                NetEvent::PairPrompt { reply, .. } => drop(reply.send(Some(ALL))),
                NetEvent::Parked { id, .. } => seen.lock().unwrap().push((id, true)),
                NetEvent::Unparked(id) => seen.lock().unwrap().push((id, false)),
                _ => {}
            }
        }
    });
    let id = s.settings.read().await.id;
    Computer {
        s,
        id,
        parked,
        _dir: dir,
    }
}

/// Listens on 127.0.0.1, as a host does.
async fn listen(c: &Computer) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = listener.local_addr().unwrap();
    c.s.settings.write().await.port = at.port();
    tokio::spawn(serve(c.s.clone(), listener));
    at
}

/// Up to 20 seconds, over before the next ping would find a guest gone.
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

/// Parks `guest` on `host` and waits until all it keeps are parked.
async fn park(guest: &Computer, host: &Computer, at: SocketAddr) -> Parker {
    let p = Parker::start(&guest.s, at, host.id, Arc::new(Notify::new())).unwrap();
    let full = || p.parked() == PER_GUEST && host.s.parked.count(guest.id) == PER_GUEST;
    wait_for("both to park", full).await;
    p
}

async fn pair_over(conn: &mut Connection, from: &Computer) {
    let started = pair_start(conn, &from.s, ALL, ALL).await.unwrap();
    pair_finish(conn, &from.s, started, async { true }, || {})
        .await
        .unwrap();
}

async fn stored(on: &Computer, id: InstanceId) -> Peer {
    let peers = on.s.peers.read().await;
    peers.iter().find(|p| p.id == id).cloned().expect("paired")
}

async fn status(conn: &mut Connection) -> Response {
    conn.request(&Request::Status).await.unwrap()
}

#[tokio::test]
async fn a_guest_parks_on_its_host_which_lists_it() {
    let (host, guest) = (computer("Host").await, computer("Guest").await);
    let at = listen(&host).await;
    let p = park(&guest, &host, at).await;
    assert!(host.parked.lock().unwrap().contains(&(guest.id, true)));
    assert!(
        host.s
            .parked
            .holds(guest.id, &guest.s.identity.fingerprint())
    );
    // Gone with the guest's copy.
    drop(p);
    wait_for("it to go", || host.s.parked.count(guest.id) == 0).await;
}

#[tokio::test]
async fn the_host_pairs_by_calling_back_and_the_guest_parks_another_in_its_place() {
    let (host, guest) = (computer("Host").await, computer("Guest").await);
    let at = listen(&host).await;
    let p = park(&guest, &host, at).await;
    let call = Connection::call_back(&host.s, guest.id, "Guest").await;
    let mut conn = call.expect("parked").unwrap();
    assert_eq!((conn.peer_id(), conn.dialled()), (guest.id, None));
    pair_over(&mut conn, &host).await;
    let on_host = stored(&host, guest.id).await;
    assert_eq!(on_host.last_address, None, "nothing to dial");
    // It called the host from the host's own address, so it may dial that.
    assert_eq!(stored(&guest, host.id).await.last_address, Some(at));
    let full = || p.parked() == PER_GUEST && host.s.parked.count(guest.id) == PER_GUEST;
    wait_for("another to park", full).await;
    let mut conn = Connection::call_back_peer(&host.s, &on_host)
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(status(&mut conn).await, Response::Status { .. }));
}

#[tokio::test]
async fn paired_from_the_guest_both_reach_each_other() {
    let (host, guest) = (computer("Host").await, computer("Guest").await);
    let at = listen(&host).await;
    let mut conn = Connection::open(at, &guest.s).await.unwrap();
    pair_over(&mut conn, &guest).await;
    let on_host = stored(&host, guest.id).await;
    assert_eq!(on_host.last_address, None, "its hello named no port");
    assert!(
        Connection::call_back_peer(&host.s, &on_host)
            .await
            .is_none()
    );
    let _p = park(&guest, &host, at).await;
    let mut back = Connection::call_back_peer(&host.s, &on_host)
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(status(&mut back).await, Response::Status { .. }));
    let on_guest = stored(&guest, host.id).await;
    let mut there = Connection::open_peer(at, &guest.s, &on_guest)
        .await
        .unwrap();
    assert!(matches!(status(&mut there).await, Response::Status { .. }));
}

#[tokio::test]
async fn a_host_not_paired_with_the_guest_may_only_pair_through_a_call_back() {
    let (host, guest) = (computer("Host").await, computer("Guest").await);
    let at = listen(&host).await;
    let _p = park(&guest, &host, at).await;
    let mut conn = Connection::call_back(&host.s, guest.id, "Guest")
        .await
        .unwrap()
        .unwrap();
    let reply = status(&mut conn).await;
    assert!(
        matches!(&reply, Response::Refused { reason } if reason.contains("paired")),
        "{reply:?}"
    );
}

#[tokio::test]
async fn nothing_parks_inside_a_call_back() {
    let (host, guest) = (computer("Host").await, computer("Guest").await);
    let at = listen(&host).await;
    let _p = park(&guest, &host, at).await;
    let mut conn = Connection::call_back(&host.s, guest.id, "Guest")
        .await
        .unwrap()
        .unwrap();
    let reply = conn.request(&Request::Park).await.unwrap();
    assert!(matches!(reply, Response::Refused { .. }), "{reply:?}");
}

#[tokio::test]
async fn another_computer_using_a_paired_guests_id_cannot_park_in_its_place() {
    let (host, guest) = (computer("Host").await, computer("Guest").await);
    let at = listen(&host).await;
    let mut conn = Connection::open(at, &guest.s).await.unwrap();
    pair_over(&mut conn, &guest).await;
    let impostor = computer("Guest").await;
    impostor.s.settings.write().await.id = guest.id;
    let _p = Parker::start(&impostor.s, at, host.id, Arc::new(Notify::new())).unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(host.s.parked.count(guest.id), 0);
    let on_host = stored(&host, guest.id).await;
    assert!(
        Connection::call_back_peer(&host.s, &on_host)
            .await
            .is_none()
    );
}

#[tokio::test]
async fn a_computer_paired_with_the_host_pairs_and_talks_with_the_guest_through_it() {
    let (host, guest, third) = (
        computer("Host").await,
        computer("Guest").await,
        computer("Third").await,
    );
    let at = listen(&host).await;
    for c in [&guest, &third] {
        let mut conn = Connection::open(at, &c.s).await.unwrap();
        pair_over(&mut conn, c).await;
    }
    let p = park(&guest, &host, at).await;
    let host_for_third = stored(&third, host.id).await;
    let open_host = || Connection::open_peer(at, &third.s, &host_for_third);
    let Response::Status { reachable, .. } = status(&mut open_host().await.unwrap()).await else {
        panic!("no status");
    };
    assert!(reachable.iter().any(|r| r.id == guest.id), "{reachable:?}");
    let mut through = Connection::through(open_host().await.unwrap(), guest.id, &third.s)
        .await
        .unwrap();
    pair_over(&mut through, &third).await;
    assert_eq!(stored(&guest, third.id).await.via, Some(host.id));
    let on_third = stored(&third, guest.id).await;
    assert_eq!((on_third.via, on_third.last_address), (Some(host.id), None));
    let full = || p.parked() == PER_GUEST && host.s.parked.count(guest.id) == PER_GUEST;
    wait_for("another to park", full).await;
    let relay = open_host().await.unwrap();
    let mut conn = Connection::open_peer_through(relay, &third.s, &on_third)
        .await
        .unwrap();
    assert!(matches!(status(&mut conn).await, Response::Status { .. }));
}
