//! A copy behind NAT and the copy on its host, as two app cores on one
//! computer driven through actions. The guest listens on IPv6 loopback
//! only, which the host never hears of: its calls come from 127.0.0.1, so
//! the host can't dial it back, as with a container's unpublished port. The
//! guest finds the host at an address the test gives it, as it would at
//! `host.docker.internal`.

mod core_support;

use core_support::*;
use project_transfer::core::{
    Action, AppCore, HostSearch, PairState, PromptState, StartOptions, TransferState,
};
use project_transfer::discovery::Discovered;
use project_transfer::model::{Direction, InstanceId};
use project_transfer::store::Store;
use project_transfer::transfer::TransferRequest;
use project_transfer::update::Updates;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::Path;
use std::time::{Duration, Instant};

/// None where this computer has no IPv6 loopback to hide behind.
fn start_guest(dir: &Path, host_port: u16) -> Option<AppCore> {
    let host = SocketAddr::from((Ipv4Addr::LOCALHOST, host_port));
    let opts = StartOptions {
        discovery: false,
        bind_ip: IpAddr::V6(Ipv6Addr::LOCALHOST),
        preferred_port: 0,
        home: Some(dir.join("user")),
        hosts: HostSearch::At(vec![host], Duration::from_millis(200)),
        updates: Updates::Off,
        control: project_transfer::core::ControlPort::Never,
        program: None,
        pace: Default::default(),
    };
    let store = Store::open_at(dir.join("home")).unwrap();
    let Ok(core) = AppCore::start_with(store, None, opts) else {
        eprintln!("skipped: no IPv6 loopback here");
        return None;
    };
    core.act(Action::SetProjectsFolder(dir.join("Dev")));
    Some(core)
}

fn id(core: &AppCore) -> InstanceId {
    core.state().me.id
}

fn listed(on: &AppCore, other: InstanceId) -> Option<Discovered> {
    on.state()
        .discovered
        .iter()
        .find(|d| d.id == other)
        .cloned()
}

/// `from` asks to pair with `to` as it lists it; `to` accepts.
fn pair(from: &AppCore, to: &AppCore) {
    let target = listed(from, id(to)).expect("listed");
    from.act(Action::Pair {
        target,
        requested: ALL,
        offered: ALL,
    });
    wait(to, "the pairing prompt", |s| s.pair_prompt.is_some());
    to.act(Action::AnswerPair(Some(ALL)));
    wait(from, "the other side to accept", |s| {
        s.pairing.as_ref().is_some_and(|p| p.other_accepted)
    });
    from.act(Action::ConfirmPairCode(true));
    wait(from, "pairing to finish", |s| {
        s.pairing
            .as_ref()
            .is_some_and(|p| p.state == PairState::Done)
    });
    wait(to, "the prompt to finish", |s| {
        s.pair_prompt
            .as_ref()
            .is_some_and(|p| p.state == PromptState::Done)
    });
    assert_eq!(to.sounds_played(), 1, "the request is heard as it comes");
}

fn online(on: &AppCore, other: InstanceId) {
    on.act(Action::SelectPeer(other));
    wait(on, "the other to be online", |s| {
        s.peer(other).is_some_and(|v| v.online)
    });
}

/// Pushes a new project with `file` from `from` to `to`, and checks it landed.
fn push(from: &AppCore, from_dir: &Path, to: &AppCore, to_dir: &Path, file: &str) {
    let src = from_dir.join("src").join(file);
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join(file), file).unwrap();
    from.act(Action::CreateProject {
        name: file.into(),
        folder: src,
    });
    from.settle();
    let project = from
        .state()
        .projects
        .iter()
        .find(|p| p.name == file)
        .unwrap()
        .id;
    // Just after a restart, the guest may not have parked again yet. It is
    // soon back, and doesn't wait as long as it may between later tries.
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        from.act(Action::Prepare(TransferRequest {
            peer: id(to),
            project,
            direction: Direction::Push,
            send_everything: false,
            only_chosen: false,
        }));
        wait(from, "the preview", |s| {
            matches!(
                s.transfer,
                TransferState::Ready(_) | TransferState::Failed(_)
            )
        });
        if matches!(from.state().transfer, TransferState::Ready(_)) {
            break;
        }
        assert!(Instant::now() < end, "{:?}", from.state().transfer);
        from.act(Action::DismissTransfer);
        std::thread::sleep(Duration::from_millis(500));
    }
    from.act(Action::Execute);
    wait(from, "the push", |s| {
        matches!(s.transfer, TransferState::Finished(_))
    });
    from.act(Action::DismissTransfer);
    let landed = to_dir.join("Dev").join(file).join(file);
    assert_eq!(std::fs::read_to_string(landed).unwrap(), file);
}

/// Waits for a stopped core to let go of `port`.
fn free(port: u16) {
    for _ in 0..2_400 {
        if std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("port {port} stayed in use");
}

#[test]
fn a_guest_and_its_host_find_each_other_with_nothing_typed() {
    let (dh, dg) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let host = start(dh.path());
    let started = Instant::now();
    let Some(guest) = start_guest(dg.path(), host.port()) else {
        return;
    };
    wait(&guest, "the host to be listed", |s| {
        s.discovered.iter().any(|d| d.id == id(&host))
    });
    // It has nothing to dial: the guest parks connections on it.
    wait(&host, "the guest to be listed", |s| {
        s.discovered
            .iter()
            .any(|d| d.id == id(&guest) && d.addrs.is_empty())
    });
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
    // A host that stops answering is no longer listed.
    drop(host);
    let gone = |s: &project_transfer::core::UiState| s.discovered.is_empty();
    wait_soon(&guest, "the host to be lost", gone);
}

#[test]
fn the_host_pairs_with_its_guest_and_both_poll_and_push_both_ways() {
    let (dh, dg) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let host = start(dh.path());
    let Some(guest) = start_guest(dg.path(), host.port()) else {
        return;
    };
    wait(&host, "the guest to be listed", |s| {
        s.discovered.iter().any(|d| d.id == id(&guest))
    });
    pair(&host, &guest);
    online(&host, id(&guest));
    online(&guest, id(&host));
    push(&host, dh.path(), &guest, dg.path(), "garden");
    push(&guest, dg.path(), &host, dh.path(), "orchard");
}

#[test]
fn a_guest_pairs_with_its_host_and_both_keep_working_after_each_restarts() {
    let (dh, dg) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let host = start(dh.path());
    let port = host.port();
    let Some(guest) = start_guest(dg.path(), port) else {
        return;
    };
    wait(&guest, "the host to be listed", |s| {
        s.discovered.iter().any(|d| d.id == id(&host))
    });
    pair(&guest, &host);
    online(&host, id(&guest));
    // The guest comes back with a new port, as a container would with a new
    // address; the host still reaches it.
    let guest_id = id(&guest);
    drop(guest);
    let guest = start_guest(dg.path(), port).unwrap();
    assert_eq!(id(&guest), guest_id);
    host.act(Action::SelectPeer(guest_id));
    push(&host, dh.path(), &guest, dg.path(), "garden");
    // So does the host, on its saved port.
    let host_id = id(&host);
    drop(host);
    free(port);
    let host = start(dh.path());
    assert_eq!((id(&host), host.port()), (host_id, port));
    online(&guest, host_id);
    push(&host, dh.path(), &guest, dg.path(), "orchard");
    push(&guest, dg.path(), &host, dh.path(), "meadow");
}
