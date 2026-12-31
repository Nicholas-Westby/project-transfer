//! Two app cores on 127.0.0.1, driven only through actions, as the UI would.
#![allow(dead_code)]

pub mod batch;

use project_transfer::core::{Action, AppCore, ControlPort, HostSearch, StartOptions, UiState};
use project_transfer::model::Permissions;
use project_transfer::store::Store;
use project_transfer::update::Updates;
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;
use std::time::{Duration, Instant};

pub const ALL: Permissions = Permissions {
    may_push_to_me: true,
    may_pull_from_me: true,
};

pub const NONE: Permissions = Permissions {
    may_push_to_me: false,
    may_pull_from_me: false,
};

pub fn start(dir: &Path) -> AppCore {
    start_with(dir, ControlPort::Never)
}

/// Like `start`, answering other programs on any free port.
pub fn start_with_api(dir: &Path) -> AppCore {
    start_with(dir, ControlPort::At(0))
}

fn start_with(dir: &Path, control: ControlPort) -> AppCore {
    let opts = StartOptions {
        discovery: false,
        bind_ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
        preferred_port: 0,
        // Not the real home: on Windows the temp folder is inside it, and
        // the other core would place this one's folders back on the originals.
        home: Some(dir.join("user")),
        hosts: HostSearch::Off,
        updates: Updates::Off,
        control,
        program: Some(env!("CARGO_BIN_EXE_project-transfer").into()),
    };
    let core = AppCore::start_with(Store::open_at(dir.join("home")).unwrap(), None, opts).unwrap();
    core.act(Action::SetProjectsFolder(dir.join("Dev")));
    core
}

/// Waits until the state is as `f` wants it. The limit only ends a test that
/// hangs: a busy computer can take many seconds over a pairing or a shell. A
/// command that a test stops has to last longer than this.
pub fn wait(core: &AppCore, what: &str, f: impl Fn(&UiState) -> bool) {
    wait_within(core, Duration::from_secs(60), what, f);
}

/// Like `wait`, for what the app would come to by itself within a minute, at
/// its next look or when it gives up on the other computer: it has to come
/// before that, or the test shows nothing.
pub fn wait_soon(core: &AppCore, what: &str, f: impl Fn(&UiState) -> bool) {
    wait_within(core, Duration::from_secs(20), what, f);
}

fn wait_within(core: &AppCore, limit: Duration, what: &str, f: impl Fn(&UiState) -> bool) {
    let end = Instant::now() + limit;
    while Instant::now() < end {
        if f(&core.state()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let s = core.state();
    panic!(
        "timed out waiting for {what}; transfer {:?}; activity {:#?}",
        s.transfer, s.activity
    );
}

/// Makes of the files in `dir`, whose core is closed, what a version of the
/// app from before protocol 6 would have left: a P-256 identity, and the
/// paired computers by the SHA-256 of theirs.
pub fn left_by_an_older_version(dir: &Path) {
    let identity = dir.join("home/identity");
    std::fs::remove_dir_all(&identity).unwrap();
    std::fs::create_dir(&identity).unwrap();
    let cert = include_bytes!("../../src/identity/testdata/older-cert.der");
    let key = include_bytes!("../../src/identity/testdata/older-key.der");
    std::fs::write(identity.join("cert.der"), cert).unwrap();
    std::fs::write(identity.join("key.der"), key).unwrap();
    let file = dir.join("home/peers.json");
    let peers = std::fs::read_to_string(&file).unwrap();
    let mut peers: serde_json::Value = serde_json::from_str(&peers).unwrap();
    for p in peers.as_array_mut().unwrap() {
        p["fingerprint"] = "5c".repeat(32).into();
    }
    std::fs::write(&file, peers.to_string()).unwrap();
}

/// A and B found each other; A has started pairing and B shows the prompt.
pub fn start_pairing(da: &Path, db: &Path) -> (AppCore, AppCore) {
    start_pairing_offering(da, db, ALL)
}

/// Like `start_pairing`, with A letting B do only what `offered` allows.
pub fn start_pairing_offering(da: &Path, db: &Path, offered: Permissions) -> (AppCore, AppCore) {
    pairing_between(start(da), start(db), offered)
}

/// Like `start_pairing_offering`, between cores already started.
pub fn pairing_between(a: AppCore, b: AppCore, offered: Permissions) -> (AppCore, AppCore) {
    let b_id = b.state().me.id;
    a.act(Action::AddByAddress(format!("127.0.0.1:{}", b.port())));
    wait(&a, "B to be found", |s| {
        s.discovered.iter().any(|d| d.id == b_id)
    });
    let found = a.state().discovered.clone();
    let target = found.into_iter().find(|d| d.id == b_id).unwrap();
    a.act(Action::Pair {
        target,
        requested: ALL,
        offered,
    });
    wait(&b, "the pairing prompt", |s| s.pair_prompt.is_some());
    (a, b)
}
