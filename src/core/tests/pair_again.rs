//! Computers whose pairing is from before they had their present keys.

use super::paired::*;
use super::*;
use crate::discovery::Discovered;
use crate::model::Peer;
use crate::net::NetEvent;

const WHY: &str = "because this version of Project Transfer tells computers apart by new, \
                   stronger keys";

/// `on` has `other` as a version before protocol 6 stored it.
fn pair_older(
    on: &Fixture,
    other: &Fixture,
    last_address: Option<SocketAddr>,
    via: Option<InstanceId>,
) {
    pair(on, other, last_address, via);
    let mut peers = on.core.core.shared.peers.blocking_write();
    let on_it = peers.iter_mut().find(|p| p.id == id(other)).unwrap();
    on_it.fingerprint = "5c".repeat(32);
    on.store().save_peers(&peers).unwrap();
    drop(peers);
    sync(on);
}

fn failure(of: &Fixture) -> String {
    wait_until(&of.core, "pairing to fail", |s| {
        let state = s.pairing.as_ref().map(|p| &p.state);
        matches!(state, Some(PairState::Failed(_)))
    });
    format!("{:?}", of.core.state().pairing.clone().unwrap().state)
}

#[test]
fn it_is_left_alone_and_the_reason_given() {
    let [w, m, v] = trio();
    // Neither its own address nor the relay is tried.
    pair_older(&w, &v, Some(at(&v)), Some(id(&m)));
    let before = v.core.state().activity.len();
    let err = format!("{:#}", connect(&w, id(&v)).unwrap_err());
    let v_name = name(&v);
    assert!(
        err.starts_with(&format!("{v_name} has to be paired again, {WHY}.")),
        "{err}"
    );
    assert!(err.ends_with("choose Pair again under Manage paired computers."));
    v.core.settle();
    assert_eq!(v.core.state().activity.len(), before);
}

/// Pairing with the computer behind it wouldn't help.
#[test]
fn a_relay_to_pair_again_is_the_reason_given() {
    let [w, m, v] = trio();
    pair_older(&w, &m, Some(at(&m)), None);
    pair(&w, &v, None, Some(id(&m)));
    let err = format!("{:#}", connect(&w, id(&v)).unwrap_err());
    let m = name(&m);
    let want = format!(
        "Could not reach {m}, which passes the connection along: {m} has to be paired again, \
         {WHY}."
    );
    assert!(err.starts_with(&want), "{err}");
}

#[test]
fn a_relay_says_when_it_is_the_one_that_has_to_pair_again() {
    let [w, m, v] = trio();
    pair_older(&m, &v, Some(at(&v)), None);
    pair(&w, &v, None, Some(id(&m)));
    let err = format!("{:#}", connect(&w, id(&v)).unwrap_err());
    let (m, v) = (name(&m), name(&v));
    let want = format!(
        "{m}, which passes the connection along, says: {v} has to be paired with {m} again \
         first."
    );
    assert_eq!(err, want);
}

/// Its last address may be someone else's by now, who must not end up
/// paired in its place.
#[test]
fn another_computer_at_its_last_address_is_not_asked_to_pair() {
    let [w, v, x] = [(); 3].map(|_| Fixture::new());
    pair_older(&w, &v, Some(at(&x)), None);
    w.act(Action::Pair {
        target: Discovered {
            addrs: vec![at(&x)],
            via: None,
            ..listed_through(&v, id(&x))
        },
        requested: ALL,
        offered: ALL,
    });
    let why = failure(&w);
    let want = format!(
        "{} isn't at {} any more: another computer answers there.",
        name(&v),
        at(&x)
    );
    assert!(why.contains(&want), "{why}");
    assert!(x.core.state().pair_prompt.is_none());
}

/// It may have moved, or be out of sight since: whatever was known of it is
/// tried, its own address first.
#[test]
fn it_is_asked_to_pair_wherever_it_can_be_reached() {
    let [w, m, v] = trio();
    pair_older(&w, &v, Some(closed_port()), Some(id(&m)));
    pair_older(&v, &w, None, None);
    w.act(Action::SelectPeer(id(&v)));
    w.act(Action::Pair {
        target: Discovered {
            addrs: vec![closed_port()],
            ..listed_through(&v, id(&m))
        },
        requested: ALL,
        offered: ALL,
    });
    wait_until(&v.core, "the prompt", |s| s.pair_prompt.is_some());
    v.act(Action::AnswerPair(Some(ALL)));
    wait_until(&w.core, "the answer", |s| {
        s.pairing.as_ref().is_some_and(|p| p.other_accepted)
    });
    w.act(Action::ConfirmPairCode(true));
    wait_until(&w.core, "it to be online", |s| {
        s.peer(id(&v)).is_some_and(|p| p.online)
    });
    for (on, other) in [(&w, &v), (&v, &w)] {
        let keys = other.core.core.shared.identity.fingerprint();
        assert_eq!(stored(on, id(other)).fingerprint, keys);
        assert_eq!(saved(on, id(other)).fingerprint, keys);
    }
}

/// Selected all along, it shows as online without a wait for the next poll.
#[test]
fn it_is_asked_as_soon_as_it_is_paired_again() {
    let [w, v] = [(); 2].map(|_| Fixture::new());
    // Hearing the call is enough: how long a handshake takes is up to the
    // machine.
    let there = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    pair_older(&w, &v, there.local_addr().ok(), None);
    w.act(Action::SelectPeer(id(&v)));
    w.core.settle();
    let shared = &w.core.core.shared;
    let again = {
        let mut peers = shared.peers.blocking_write();
        peers[0].fingerprint = v.core.core.shared.identity.fingerprint();
        peers[0].clone()
    };
    let since = Instant::now();
    let again = NetEvent::Paired {
        peer: again,
        asked_here: true,
    };
    shared.events.send(again).unwrap();
    there.accept().unwrap();
    let waited = since.elapsed();
    assert!(waited < poll::POLL_EVERY / 2, "{waited:?}");
}

#[test]
fn each_start_names_them_all_until_they_are_paired_again() {
    let [w, v, x] = [(); 3].map(|_| Fixture::new());
    pair_older(&w, &v, None, None);
    pair_older(&w, &x, None, None);
    let dir = w.dir;
    drop(w.core);
    let said = |dir: &Path| {
        let core = AppCore::start_with(store_in(dir), None, opts(dir)).unwrap();
        let s = core.state();
        let lines = s.activity.iter().filter(|l| l.text.contains(WHY));
        lines.map(|l| l.text.clone()).collect::<Vec<_>>()
    };
    let told = said(dir.path());
    assert_eq!(told.len(), 1, "{told:?}");
    let both = format!("{} and {} have to be paired again", name(&v), name(&x));
    assert!(told[0].starts_with(&both), "{told:?}");

    let mut peers: Vec<Peer> = store_in(dir.path()).load_peers().unwrap();
    for p in &mut peers {
        p.fingerprint = "5c".repeat(48);
    }
    store_in(dir.path()).save_peers(&peers).unwrap();
    let told = said(dir.path());
    assert!(told.is_empty(), "{told:?}");
}
