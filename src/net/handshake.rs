//! TLS and the hello exchange on the calling side, the same for a direct
//! connection, one a paired computer passes along, and a call back through a
//! connection parked here.

use super::client::{Connection, Io, NotThePairedComputer};
use super::fault::lost;
use super::gate::IDENTITY_CHANGED_THERE;
use super::{OlderVersion, Shared, older, other_keys, tls};
use crate::address::own_ips;
use crate::model::{InstanceId, Peer};
use crate::protocol::{PROTOCOL_VERSION, Request, Response, read_msg, write_msg};
use anyhow::{Context, anyhow, bail};
use rustls::pki_types::ServerName;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::{Instant, timeout_at};
use tokio_rustls::TlsConnector;
use tracing::debug;

const HANDSHAKE_WAIT: Duration = Duration::from_secs(10);

/// The paired computer passing a connection along.
pub(super) struct Via<'a> {
    pub id: InstanceId,
    pub name: &'a str,
}

/// How a connection reaches the other computer.
pub(super) enum Route<'a> {
    /// Dialled at this address.
    Direct(SocketAddr),
    /// Passed along by a paired computer, dialled at its address.
    Relayed(Via<'a>, SocketAddr),
    /// Through a connection the computer called `name` keeps open here,
    /// which came from `from`; nothing can dial it there.
    CalledBack { name: &'a str, from: SocketAddr },
}

/// TLS, then the hello exchange, over a TCP stream, a relay's connection or
/// a parked one, so every way in is checked like a direct one. With
/// `expected`, whoever answers must hold that paired computer's keys before
/// it hears anything about this one.
pub(super) async fn handshake<IO: Io + 'static>(
    io: IO,
    route: Route<'_>,
    shared: &Shared,
    expected: Option<&Peer>,
) -> anyhow::Result<Connection> {
    // The relay's address would point at the relay, not at the computer that
    // failed to answer.
    let place = match &route {
        Route::Direct(addr) => addr.to_string(),
        Route::Relayed(relay, _) => format!("the computer reached through {}", relay.name),
        Route::CalledBack { name, .. } => name.to_string(),
    };
    let lead = upper_first(&place);
    let late = || {
        anyhow!(
            "{lead} did not finish the secure handshake within 10 seconds. Try again, and \
             check that it is running Project Transfer."
        )
    };
    let failed = || format!("Could not set up a secure connection to {place}");
    let connector = TlsConnector::from(Arc::new(tls::client_config(&shared.identity)?));
    let name = ServerName::try_from(tls::SERVER_NAME)?;
    let deadline = Instant::now() + HANDSHAKE_WAIT;
    let mut stream = match timeout_at(deadline, connector.connect(name, io)).await {
        Ok(Err(e)) if older::answered(&e) => {
            debug!("{place} knows no way to connect with this version: {e}");
            let who = expected.map_or(lead.as_str(), |p| &p.name);
            return Err(OlderVersion::of(who).into());
        }
        Ok(connected) => connected.map_err(lost).with_context(failed)?,
        Err(_) => return Err(late()),
    };
    // Boxing the stream hides the TLS session, so read the keys first.
    let peer_fingerprint = tls::peer_fingerprint(stream.get_ref().1.peer_certificates())?;
    if let Some(p) = expected
        && p.fingerprint != peer_fingerprint
    {
        debug!("another computer than {} answered at {place}", p.name);
        return Err(NotThePairedComputer::instead_of(p, &route).into());
    }
    let hello = hello(shared, &route).await;
    let reply = timeout_at(deadline, async {
        write_msg(&mut stream, &hello).await?;
        read_msg::<_, Response>(&mut stream).await
    })
    .await
    .map_err(|_| late())?
    .map_err(lost)
    .with_context(failed)?;
    let (peer_id, peer_name) = match reply.made_plain(None) {
        Response::Hello { id, name, version } if version == PROTOCOL_VERSION => (id, name),
        Response::Hello { version, .. } => bail!(
            "{lead} runs a different version of Project Transfer (protocol {version}). Update \
             both computers to the same version."
        ),
        Response::Refused { reason } => bail!("{reason}"),
        other => bail!("{lead} answered hello with {other:?}"),
    };
    if other_keys(shared, peer_id, &peer_fingerprint).await {
        debug!("{peer_name} at {place} has other keys than the paired one");
        let why = format!("{peer_name}: {IDENTITY_CHANGED_THERE}");
        return Err(NotThePairedComputer(why).into());
    }
    debug!("connected to {peer_name} ({peer_id}) at {place}");
    let (addr, via, called_back) = match route {
        Route::Direct(addr) => (addr, None, false),
        Route::Relayed(relay, addr) => (addr, Some(relay.id), false),
        Route::CalledBack { from, .. } => (from, None, true),
    };
    Ok(Connection {
        stream: Box::new(stream),
        addr,
        via,
        called_back,
        peer_id,
        peer_name,
        peer_fingerprint,
        peer_os: None,
    })
}

async fn hello(shared: &Shared, route: &Route<'_>) -> Request {
    // Passed along, the call arrives from the relay's address, which can be
    // one of this computer's too; listed, it would be remembered as ours.
    // Called back, the other computer tells by them whether the address it
    // reached this one at is this one's own, and so worth calling again.
    let (addrs, via) = match route {
        Route::Relayed(relay, _) => (Vec::new(), Some(relay.id)),
        Route::Direct(_) | Route::CalledBack { .. } => (own_ips(), None),
    };
    let s = shared.settings.read().await;
    Request::Hello {
        id: s.id,
        name: s.name.clone(),
        version: PROTOCOL_VERSION,
        port: s.port,
        addrs,
        via,
    }
}

/// For a place named at the start of a sentence.
fn upper_first(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}
