//! A computer whose pairing is from before computers had their present keys:
//! a stranger like any other, except that it can pair again.

use super::hello_tests::{answer, hello};
use super::test_support::{addr, laptop, listen_as, shared};
use super::{Connection, NotThePairedComputer, Shared, stored_peer};
use crate::identity::{commitment, hex, nonce};
use crate::model::{InstanceId, Peer, Permissions};
use crate::protocol::{Request, Response, read_msg, write_msg};
use tokio::io::DuplexStream;
use tokio::net::TcpListener;

const ALL: Permissions = Permissions {
    may_push_to_me: true,
    may_pull_from_me: true,
};

/// Laptop, allowed everything, as a version before protocol 6 stored it.
fn older() -> Peer {
    Peer {
        fingerprint: "cd".repeat(32),
        allows: ALL,
        ..laptop()
    }
}

async fn ask(client: &mut DuplexStream, req: &Request) -> Response {
    write_msg(client, req).await.unwrap();
    read_msg(client).await.unwrap()
}

/// What `s` answers a computer that calls with `id` and the keys "ff" when
/// asked for its status.
async fn status(s: &Shared, id: InstanceId) -> Response {
    let mut client = answer(s, "10.0.0.9:50000");
    hello(&mut client, id, &["10.0.0.9"], None).await;
    ask(&mut client, &Request::Status).await
}

#[tokio::test]
async fn it_gets_nothing_it_was_allowed_until_it_is_paired_again() {
    let dir = tempfile::tempdir().unwrap();
    let (s, mut rx) = shared(dir.path());
    let (before, other) = (older(), laptop());
    let id = before.id;
    s.peers.write().await.extend([before, other.clone()]);
    let Response::Refused { reason } = status(&s, id).await else {
        panic!("it was told this computer's status");
    };
    assert!(reason.contains("aren't paired"), "{reason}");
    // A call teaches this computer nothing about it either.
    assert_eq!(s.peers.read().await[0].last_address, None);

    let mut client = answer(&s, "10.0.0.9:50000");
    hello(&mut client, id, &["10.0.0.9"], None).await;
    let mine = nonce();
    let commit = Request::PairCommit {
        commitment: commitment(&mine),
        requested: ALL,
        offered: ALL,
    };
    let _nonce = ask(&mut client, &commit).await;
    let reveal = Request::PairReveal { nonce: hex(&mine) };
    write_msg(&mut client, &reveal).await.unwrap();
    while let Some(ev) = rx.recv().await {
        if let super::NetEvent::PairPrompt { reply, .. } = ev {
            reply.send(Some(ALL)).unwrap();
            break;
        }
    }
    let _accepted: Response = read_msg(&mut client).await.unwrap();
    let confirmed = Request::PairFinal { confirmed: true };
    assert_eq!(ask(&mut client, &confirmed).await, Response::Ok);

    // In the place of the old pairing, not beside it.
    let peers = s.peers.read().await.clone();
    assert_eq!(peers.len(), 2);
    assert!(peers.contains(&other));
    assert_eq!(s.store.load_peers().unwrap(), peers);
    assert!(stored_peer(&s, id, "ff").await.is_some());
    assert!(matches!(status(&s, id).await, Response::Status { .. }));
}

/// The way in is for the old pairing alone: once paired again, whoever uses
/// the id with other keys is refused, as ever.
#[tokio::test]
async fn other_keys_than_those_of_a_present_pairing_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _rx) = shared(dir.path());
    let now = laptop();
    let id = now.id;
    s.peers.write().await.push(now);
    let mut client = answer(&s, "10.0.0.9:50000");
    let hello = Request::Hello {
        id,
        name: "Laptop".into(),
        version: crate::protocol::PROTOCOL_VERSION,
        port: 4242,
        addrs: vec![],
        via: None,
    };
    let Response::Refused { reason } = ask(&mut client, &hello).await else {
        panic!("it was greeted");
    };
    assert!(reason.contains("identity changed"), "{reason}");
}

/// Two pairings can both open before either has replaced the old keys.
#[tokio::test]
async fn a_late_pairing_cannot_replace_fresh_keys() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _rx) = shared(dir.path());
    let before = older();
    s.peers.write().await.push(before.clone());
    let now = Peer {
        id: before.id,
        ..laptop()
    };
    super::remember(&s, now.clone()).await.unwrap();
    let late = Peer {
        fingerprint: "ab".repeat(48),
        ..now.clone()
    };
    assert!(super::remember(&s, late).await.is_err());
    assert_eq!(s.peers.read().await.as_slice(), std::slice::from_ref(&now));
    assert_eq!(s.store.load_peers().unwrap(), [now]);
}

/// Calling it, only pairing gets through: anything meant for the paired
/// computer ends before this one says who it is.
#[tokio::test]
async fn calling_it_works_for_pairing_alone() {
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (s, _rx) = shared(d1.path());
    let (other, _rx2) = shared(d2.path());
    let before = Peer {
        id: other.settings.read().await.id,
        ..older()
    };
    s.peers.write().await.push(before.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = listener.local_addr().unwrap();
    let heard = tokio::spawn(async move {
        let mut heard = Vec::new();
        for _ in 0..2 {
            let (tcp, _) = listener.accept().await.unwrap();
            heard.push(listen_as(other.clone(), tcp).await.unwrap());
        }
        heard
    });
    let err = Connection::open_peer(at, &s, &before).await.err().unwrap();
    assert!(err.is::<NotThePairedComputer>(), "{err:#}");
    let conn = Connection::open(at, &s).await.unwrap();
    assert_eq!(conn.peer_id(), before.id);
    let heard = heard.await.unwrap();
    assert!(heard[0].is_none(), "it heard {:?}", heard[0]);
    assert!(matches!(heard[1], Some(Request::Hello { .. })));
}

/// The others would ask to be passed along to it, which this computer
/// can't do without knowing who answers.
#[tokio::test]
async fn it_is_not_listed_for_the_other_paired_computers() {
    let dir = tempfile::tempdir().unwrap();
    let (s, _rx) = shared(dir.path());
    let (before, now) = (older(), laptop());
    for p in [&before, &now] {
        let at = vec![addr("10.0.0.7:4242")];
        s.found.write().await.insert(p.id, at);
    }
    s.peers.write().await.extend([before, now.clone()]);
    let caller = uuid::Uuid::new_v4();
    let status = super::status::status(&s, ALL, caller).await;
    let Response::Status { reachable, .. } = status else {
        panic!("{status:?}");
    };
    let listed: Vec<_> = reachable.iter().map(|r| r.id).collect();
    assert_eq!(listed, [now.id]);
}
