//! What the tests that talk to `session` over an in-memory pipe share.

use super::{Connection, NetEvent, Shared, tls};
use crate::identity::Identity;
use crate::model::{InstanceSettings, Peer, Permissions};
use crate::protocol::{PROTOCOL_VERSION, Request, Response, read_msg, write_msg};
use crate::store::Store;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt, DuplexStream, duplex};
use tokio::sync::RwLock;
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;

/// A computer called Desk with nothing paired and no projects.
pub(crate) fn shared(
    dir: &std::path::Path,
) -> (Shared, tokio::sync::mpsc::UnboundedReceiver<NetEvent>) {
    let store = Store::open_at(dir.to_path_buf()).unwrap();
    let identity = Identity::load_or_create(&store.identity_dir()).unwrap();
    let settings = InstanceSettings {
        id: uuid::Uuid::new_v4(),
        name: "Desk".into(),
        projects_folder: dir.join("Dev"),
        conditional_ignores: Vec::new(),
        project_ignores: Default::default(),
        recovery: Default::default(),
        extra_ignores: vec![],
        always_include: vec![],
        removed_default_ignores: vec![],
        last_peer: None,
        theme: Default::default(),
        port: 0,
        last_started: None,
        project_sort: Default::default(),
        project_order: Vec::new(),
        project_groups: Default::default(),
        command_order: Default::default(),
        command_view: Default::default(),
        watch: Default::default(),
        list_width: Default::default(),
        text_size: Default::default(),
        unwrapped: false,
        control_api: Default::default(),
        control_transfers: Default::default(),
        remote_timeout: Default::default(),
        proposals: Default::default(),
        proposal_preferences: String::new(),
        sounds: Default::default(),
        away_sounds: Default::default(),
        notifications: Default::default(),
        block_scratchpad: false,
        hide_tours: false,
        input_types: Vec::new(),
    };
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let s = Shared {
        settings: Arc::new(RwLock::new(settings)),
        peers: Arc::new(RwLock::new(vec![])),
        projects: Arc::new(RwLock::new(vec![])),
        shared_commands: Default::default(),
        secrets: Default::default(),
        store: Arc::new(store),
        identity: Arc::new(identity),
        events: tx,
        found: Default::default(),
        parked: Default::default(),
        pair_slot: Default::default(),
        writers: Default::default(),
        run_events: Default::default(),
        transfer_events: Default::default(),
        starts: Default::default(),
        continuous: Default::default(),
        home: None,
    };
    (s, rx)
}

pub(super) fn addr(s: &str) -> SocketAddr {
    s.parse().unwrap()
}

/// A connection to a paired computer called Studio, over `stream`.
pub(crate) fn studio(stream: DuplexStream) -> Connection {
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

/// A connection to Studio, which answers each request with what `with`
/// returns for it: a message, and the bytes after it.
pub(crate) fn answering(
    mut with: impl FnMut(Request) -> (serde_json::Value, Vec<u8>) + Send + 'static,
) -> Connection {
    let (ours, mut theirs) = duplex(4 * 1024 * 1024);
    tokio::spawn(async move {
        while let Ok(asked) = read_msg::<_, Request>(&mut theirs).await {
            let (answer, bytes) = with(asked);
            if write_msg(&mut theirs, &answer).await.is_err() {
                return;
            }
            let _ = theirs.write_all(&bytes).await;
        }
    });
    studio(ours)
}

/// A paired computer called Laptop, as this computer stored it, whose keys
/// nobody in these tests has.
pub(super) fn laptop() -> Peer {
    Peer {
        id: uuid::Uuid::new_v4(),
        name: "Laptop".into(),
        fingerprint: "cd".repeat(48),
        allows: Permissions::default(),
        granted: Permissions::default(),
        last_address: None,
        via: None,
    }
}

/// Completes TLS as `who` at the far end of `stream` and returns the first
/// message it hears, if any. It answers a hello with its own, as any
/// Project Transfer would.
pub(super) fn listen_as(
    who: Shared,
    stream: impl AsyncRead + AsyncWrite + Unpin + Send + 'static,
) -> JoinHandle<Option<Request>> {
    tokio::spawn(async move {
        let acceptor = TlsAcceptor::from(Arc::new(tls::server_config(&who.identity).unwrap()));
        let mut tls = acceptor.accept(stream).await.ok()?;
        let first: Request = read_msg(&mut tls).await.ok()?;
        let (id, name) = {
            let s = who.settings.read().await;
            (s.id, s.name.clone())
        };
        let hello = Response::Hello {
            id,
            name,
            version: PROTOCOL_VERSION,
        };
        let _ = write_msg(&mut tls, &hello).await;
        Some(first)
    })
}
