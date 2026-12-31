//! Accepts connections, checks who is calling, and dispatches requests.

use super::client::Io;
use super::gate::{self, Refusal};
use super::handlers::{self, Ctx, SessionState};
use super::offer;
use super::older::OlderCallers;
use super::pair_server::{self, After, Caller};
use super::park::{self, Guest};
use super::relay;
use super::routes::{callback, refresh_address, refresh_via, relay_of};
use super::status::{project_info, status};
use super::{NetEvent, Shared, other_keys, stored_peer, tls};
use crate::address::is_local;
use crate::protocol::{PROTOCOL_VERSION, Request, Response, read_msg, read_msg_limited, write_msg};
use anyhow::Context;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::time::timeout;
use tokio_rustls::TlsAcceptor;
use tracing::{debug, info, warn};

const HANDSHAKE_WAIT: Duration = Duration::from_secs(10);
const HELLO_WAIT: Duration = Duration::from_secs(10);
/// Strangers may not hold connections open indefinitely.
const UNPAIRED_IDLE: Duration = Duration::from_secs(180);
/// Hello and pairing messages are tiny; strangers get no room to make us allocate.
pub(super) const UNPAIRED_MAX: u32 = 64 * 1024;

pub async fn serve(shared: Shared, listener: tokio::net::TcpListener) -> anyhow::Result<()> {
    let acceptor = TlsAcceptor::from(Arc::new(tls::server_config(&shared.identity)?));
    let older = OlderCallers::default();
    loop {
        let (tcp, remote) = match listener.accept().await {
            Ok(x) => x,
            Err(e) => {
                // Usually out of file descriptors; back off rather than spin.
                warn!("could not accept a connection: {e}");
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }
        };
        // Listening on IPv6 too, IPv4 callers arrive as ::ffff:a.b.c.d.
        let remote = SocketAddr::new(remote.ip().to_canonical(), remote.port());
        if !accept_source(remote) {
            warn!("dropped a connection from {remote}: not a private network address");
            continue;
        }
        let _ = tcp.set_nodelay(true);
        keep_alive(&tcp);
        let (shared, acceptor, older) = (shared.clone(), acceptor.clone(), older.clone());
        tokio::spawn(async move {
            match connection(&shared, acceptor, tcp, remote, Side::Direct).await {
                Ok(()) => debug!("connection from {remote} closed"),
                Err(e) if older.heard(&shared, remote, &e).await => {}
                Err(e) => info!("connection from {remote} ended: {e:#}"),
            }
        });
    }
}

/// A computer that goes away without closing its connection, put to sleep
/// or taken off the network, is noticed within a few minutes: its session
/// ends, which frees what it held here, such as a project it was pushing
/// into (`Writers`).
pub(super) fn keep_alive(tcp: &tokio::net::TcpStream) {
    let probes = socket2::TcpKeepalive::new()
        .with_time(Duration::from_secs(60))
        .with_interval(Duration::from_secs(15));
    if let Err(e) = socket2::SockRef::from(tcp).set_tcp_keepalive(&probes) {
        debug!("could not have the connection probed while it is quiet: {e}");
    }
}

/// How a session came to this computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    /// The caller dialled it.
    Direct,
    /// Through a connection this computer keeps parked on the caller, or on
    /// a computer that passed the call along. Nothing parks inside it.
    CalledBack,
}

fn accept_source(remote: SocketAddr) -> bool {
    is_local(remote.ip())
}

/// TLS as the server, then the session; keeps the connection parked after
/// it when the caller asked for that.
pub(super) async fn connection<IO: Io + 'static>(
    shared: &Shared,
    acceptor: TlsAcceptor,
    io: IO,
    remote: SocketAddr,
    side: Side,
) -> anyhow::Result<()> {
    let mut stream = timeout(HANDSHAKE_WAIT, acceptor.accept(io))
        .await
        .context("the TLS handshake took longer than 10 seconds")?
        .context("the TLS handshake failed")?;
    let fingerprint = tls::peer_fingerprint(stream.get_ref().1.peer_certificates())?;
    debug!("secure connection from {remote}");
    if let Some(guest) = session(shared, side, &mut stream, fingerprint, remote).await? {
        let parked = shared.parked.clone();
        parked.keep(shared, guest, remote, Box::new(stream)).await;
    }
    Ok(())
}

/// Everything after the handshake; generic so it can be tested without TLS.
/// Returns who asked to park the connection, if anyone did.
pub(super) async fn session<S: AsyncRead + AsyncWrite + Unpin + Send>(
    shared: &Shared,
    side: Side,
    stream: &mut S,
    fingerprint: String,
    remote: SocketAddr,
) -> anyhow::Result<Option<Guest>> {
    let first: Request = timeout(HELLO_WAIT, read_msg_limited(stream, UNPAIRED_MAX))
        .await
        .context("no hello within 10 seconds")??;
    let Request::Hello {
        id,
        name,
        version,
        port,
        addrs,
        via,
    } = first.made_plain()
    else {
        let reason = "Say hello first. Update Project Transfer on the other computer.";
        refuse(shared, stream, &remote.to_string(), &Refusal::same(reason)).await?;
        return Ok(None);
    };
    if version != PROTOCOL_VERSION {
        let reason = format!(
            "These computers run different versions of Project Transfer (protocol {version} \
             and {PROTOCOL_VERSION}). Update both to the same version."
        );
        refuse(shared, stream, &name, &Refusal::same(reason)).await?;
        return Ok(None);
    }
    if other_keys(shared, id, &fingerprint).await {
        refuse(shared, stream, &name, &Refusal::identity_changed()).await?;
        return Ok(None);
    }
    let callback = callback(remote, port, &addrs, &crate::address::own_ips());
    let relayed = via.is_some();
    let via = relay_of(shared, id, via).await;
    refresh_address(shared, id, &fingerprint, callback).await;
    refresh_via(shared, id, &fingerprint, via).await;
    let (my_id, my_name) = {
        let s = shared.settings.read().await;
        (s.id, s.name.clone())
    };
    let hello = Response::Hello {
        id: my_id,
        name: my_name,
        version: PROTOCOL_VERSION,
    };
    write_msg(stream, &hello).await?;
    debug!("{name} ({id}) at {remote} said hello");

    let mut state = SessionState::default();
    loop {
        let peer = stored_peer(shared, id, &fingerprint).await;
        let req = if peer.is_some() {
            tokio::select! {
                req = read_msg::<_, Request>(stream) => req,
                () = handlers::hangs(state.pass()) => return Ok(None),
            }
        } else {
            match timeout(UNPAIRED_IDLE, read_msg_limited(stream, UNPAIRED_MAX)).await {
                Ok(r) => r,
                Err(_) => anyhow::bail!("unpaired connection idle too long"),
            }
        };
        let req = match req {
            Ok(r) => r.made_plain(),
            Err(e) if is_eof(&e) => return Ok(None),
            Err(e) => return Err(e),
        };
        // Re-read per request so unpairing or a permission change applies at once.
        let peer = stored_peer(shared, id, &fingerprint).await;
        let peer_name = peer.as_ref().map_or(name.clone(), |p| p.name.clone());
        let my_name = shared.settings.read().await.name.clone();
        let by_offer = match gate::check(&req, peer.as_ref(), &my_name) {
            Ok(()) => false,
            Err(_) if offer::covers(shared, &state, &req, peer.as_ref()).await => true,
            Err(mut refusal) => {
                if shared.continuous.turned_away(id, &req, &shared.events) {
                    // Its user here did that, and hears that it is over.
                    refusal.ours = None;
                }
                info!(
                    "{peer_name} sent {}, which needs {:?}",
                    req.kind(),
                    gate::need(&req)
                );
                refuse(shared, stream, &peer_name, &refusal).await?;
                if matches!(req, Request::PutFile { .. }) {
                    // Its raw bytes follow and would be misread as messages.
                    return Ok(None);
                }
                continue;
            }
        };
        match req {
            Request::Hello { .. } => {
                let refusal = Refusal::same("Already said hello.");
                refuse(shared, stream, &peer_name, &refusal).await?;
            }
            Request::PairCommit {
                commitment,
                requested,
                offered,
            } => {
                let who = Caller {
                    id,
                    name: &name,
                    fingerprint: &fingerprint,
                    address: callback,
                    via,
                };
                let after = pair_server::respond(
                    shared,
                    &shared.pair_slot,
                    stream,
                    who,
                    commitment,
                    requested,
                    offered,
                )
                .await?;
                if let After::Close = after {
                    return Ok(None);
                }
            }
            Request::PairReveal { .. } | Request::PairFinal { .. } => {
                let reason = "Start pairing again; this step came out of order.";
                refuse(shared, stream, &peer_name, &Refusal::same(reason)).await?;
            }
            Request::Status => {
                let allows = peer.map(|p| p.allows).unwrap_or_default();
                write_msg(stream, &status(shared, allows, id).await).await?;
            }
            Request::Relay { to } => {
                let caller = peer.context("the gate let an unpaired peer through")?;
                relay::relay(shared, stream, &caller, to).await?;
                return Ok(None);
            }
            Request::Park => {
                let guest = Guest {
                    id,
                    name: name.clone(),
                    fingerprint: fingerprint.clone(),
                    paired: peer.is_some(),
                };
                // Inside a call back, or passed along, the connection leads
                // to another computer than the caller.
                let direct = side == Side::Direct && !relayed && id != my_id;
                if let Some(guest) = park::admit(shared, stream, guest, direct).await? {
                    return Ok(Some(guest));
                }
            }
            Request::ProjectInfo { project } => {
                write_msg(stream, &project_info(shared, project, id).await).await?;
            }
            other => {
                let peer = peer.context("the gate let an unpaired peer through")?;
                let ctx = Ctx {
                    shared,
                    peer: &peer,
                    remote,
                    by_offer,
                };
                handlers::handle(&ctx, &mut state, stream, other).await?;
            }
        }
    }
}

pub(super) fn is_eof(e: &anyhow::Error) -> bool {
    e.downcast_ref::<std::io::Error>()
        .is_some_and(|io| io.kind() == std::io::ErrorKind::UnexpectedEof)
}

/// Answers the asker with the reason worded for it, and tells this
/// computer's user in words for this side.
pub(super) async fn refuse<S: AsyncWrite + Unpin>(
    shared: &Shared,
    stream: &mut S,
    peer_name: &str,
    refusal: &Refusal,
) -> anyhow::Result<()> {
    // The user's activity line records the refusal at warn level already.
    debug!("refused {peer_name}: {}", refusal.theirs);
    if let Some(ours) = &refusal.ours {
        let _ = shared.events.send(NetEvent::Refused {
            peer_name: peer_name.to_string(),
            reason: ours.clone(),
        });
    }
    let reply = Response::Refused {
        reason: refusal.theirs.clone(),
    };
    write_msg(stream, &reply).await
}

#[cfg(test)]
#[path = "server_tests.rs"]
mod tests;
