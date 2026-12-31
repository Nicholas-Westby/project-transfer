//! The calling side: opening a connection and talking over it, directly or
//! passed along by a paired computer.

use super::Shared;
use super::fault::lost;
use super::handshake::{Route, Via, handshake};
use crate::address::is_local;
use crate::model::{InstanceId, Os, Peer};
use crate::protocol::{Request, Response, read_msg, write_msg};
use anyhow::{Context, anyhow, bail};
use std::net::SocketAddr;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tracing::debug;

const CONNECT_WAIT: Duration = Duration::from_secs(10);
/// How long a relay may take to agree or refuse. It stops looking for the
/// target sooner, so its own refusal arrives first.
const RELAY_WAIT: Duration = Duration::from_secs(15);
/// How long the end of a connection may take to go out.
const CLOSE_WAIT: Duration = Duration::from_secs(1);

/// Another computer answers where a paired one was expected: the address now
/// belongs to someone else, or the paired computer was set up again. Not a
/// refusal of anyone; whoever polls says so once.
#[derive(Debug)]
pub struct NotThePairedComputer(pub String);

impl std::fmt::Display for NotThePairedComputer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for NotThePairedComputer {}

impl NotThePairedComputer {
    /// Another computer answers where `expected` was reached by `route`.
    pub(super) fn instead_of(expected: &Peer, route: &Route<'_>) -> NotThePairedComputer {
        let name = &expected.name;
        let gone = match route {
            Route::Direct(addr) => format!("{name} isn't at {addr} any more"),
            Route::Relayed(relay, _) => {
                format!("{name} isn't reachable through {} any more", relay.name)
            }
            Route::CalledBack { .. } => {
                format!("{name} isn't reachable through the connection it keeps open here any more")
            }
        };
        NotThePairedComputer(format!(
            "{gone}: another computer answers there. If Project Transfer was set up again on \
             {name}, unpair it and pair again."
        ))
    }
}

/// What a connection runs over: a TCP stream, or a relay's encrypted
/// connection with the session to the computer behind it running inside.
/// Sync because transfers hold a shared reference to the connection across
/// awaits in spawned tasks.
pub trait Io: AsyncRead + AsyncWrite + Unpin + Send + Sync {}

impl<T: AsyncRead + AsyncWrite + Unpin + Send + Sync> Io for T {}

pub struct Connection {
    pub(super) stream: Box<dyn Io>,
    /// The address dialled, which is the relay's when `via` is set, and the
    /// one the call came from when `called_back`.
    pub(super) addr: SocketAddr,
    /// The paired computer that passed this connection along.
    pub(super) via: Option<InstanceId>,
    /// Made through a connection the other computer keeps open here.
    pub(super) called_back: bool,
    pub(super) peer_id: InstanceId,
    pub(super) peer_name: String,
    pub(super) peer_fingerprint: String,
    /// What the other computer runs, once one of its folder scans said.
    pub(super) peer_os: Option<Os>,
}

impl Connection {
    /// Connects, completes TLS and the hello exchange. Fails if the address is
    /// not private or the peer's id is stored with different keys.
    /// Whoever answers may be a stranger, so this is only for pairing; use
    /// `open_peer` to talk to a computer that is already paired.
    pub async fn open(addr: SocketAddr, shared: &Shared) -> anyhow::Result<Connection> {
        Connection::dial(addr, shared, None).await
    }

    async fn dial(
        addr: SocketAddr,
        shared: &Shared,
        expected: Option<&Peer>,
    ) -> anyhow::Result<Connection> {
        if !is_local(addr.ip()) {
            bail!(
                "{addr} is not a private network address. Project Transfer only connects to \
                 computers on your local network."
            );
        }
        let tcp = timeout(CONNECT_WAIT, TcpStream::connect(addr))
            .await
            .map_err(|_| {
                anyhow!(
                    "Could not reach {addr} within 10 seconds. Check that the other computer \
                     is on and running Project Transfer."
                )
            })?
            .with_context(|| format!("Could not connect to {addr}"))?;
        let _ = tcp.set_nodelay(true);
        // Sessions served over it once it is parked need it as much as
        // those this computer accepts.
        super::server::keep_alive(&tcp);
        handshake(tcp, Route::Direct(addr), shared, expected).await
    }

    /// Asks `relay`, a paired computer, to pass a connection along to `to`,
    /// then completes TLS and the hello exchange with `to` inside the relay's
    /// connection, so the relay only copies bytes it can't read. Like `open`,
    /// this is for pairing; use `open_peer_through` to talk to a paired
    /// computer.
    pub async fn through(
        relay: Connection,
        to: InstanceId,
        shared: &Shared,
    ) -> anyhow::Result<Connection> {
        Connection::pass_along(relay, to, shared, None).await
    }

    async fn pass_along(
        mut relay: Connection,
        to: InstanceId,
        shared: &Shared,
        expected: Option<&Peer>,
    ) -> anyhow::Result<Connection> {
        let relay_name = relay.peer_name.clone();
        let reply = timeout(RELAY_WAIT, relay.request(&Request::Relay { to }))
            .await
            .map_err(|_| {
                anyhow!(
                    "{relay_name} did not answer within 15 seconds when asked to pass the \
                     connection along. Try again in a moment."
                )
            })?
            .with_context(|| format!("{relay_name} stopped answering"))?;
        match reply {
            Response::Ok => {}
            // Unnamed, a refusal like "These computers aren't paired" would
            // seem to come from the computer behind the relay.
            Response::Refused { reason } => {
                bail!("{relay_name}, which passes the connection along, says: {reason}")
            }
            other => {
                bail!("{relay_name} answered the request to pass a connection along with {other:?}")
            }
        }
        let via = Via {
            id: relay.peer_id,
            name: &relay_name,
        };
        let route = Route::Relayed(via, relay.addr);
        let conn = handshake(relay.stream, route, shared, expected).await?;
        // Pairing has no current keys to compare, but the selected id
        // still matters, especially when restoring previous permissions.
        if expected.is_none() && conn.peer_id != to {
            bail!(
                "Another computer answered through {relay_name}. Check the computer you selected \
                 and try pairing again."
            );
        }
        Ok(conn)
    }

    /// Opens a connection to a paired computer, failing unless whoever answers
    /// has both its id and its keys. Use this for every transfer.
    pub async fn open_peer(
        addr: SocketAddr,
        shared: &Shared,
        expected: &Peer,
    ) -> anyhow::Result<Connection> {
        let conn = Connection::dial(addr, shared, Some(expected)).await?;
        if !conn.is(expected) {
            debug!(
                "{} answered at {addr} instead of {}",
                conn.peer_name, expected.name
            );
            let wrong = NotThePairedComputer::instead_of(expected, &Route::Direct(addr));
            return Err(wrong.into());
        }
        Ok(conn)
    }

    /// `through` to a paired computer, failing unless whoever answers has both
    /// its id and its keys. Use this for every transfer through a relay.
    pub async fn open_peer_through(
        relay: Connection,
        shared: &Shared,
        expected: &Peer,
    ) -> anyhow::Result<Connection> {
        let (relay_id, relay_name) = (relay.peer_id, relay.peer_name.clone());
        let conn = Connection::pass_along(relay, expected.id, shared, Some(expected)).await?;
        if !conn.is(expected) {
            debug!(
                "{} answered through {relay_name} instead of {}",
                conn.peer_name, expected.name
            );
            let via = Via {
                id: relay_id,
                name: &relay_name,
            };
            let route = Route::Relayed(via, conn.addr);
            return Err(NotThePairedComputer::instead_of(expected, &route).into());
        }
        Ok(conn)
    }

    pub(super) fn is(&self, expected: &Peer) -> bool {
        self.peer_id == expected.id && self.peer_fingerprint == expected.fingerprint
    }

    /// The paired computer that passed this connection along, if any.
    pub fn via(&self) -> Option<InstanceId> {
        self.via
    }

    /// Where this computer dialled the other one itself, which is worth
    /// trying again; never a relay's address or a parked connection's.
    pub fn dialled(&self) -> Option<SocketAddr> {
        (self.via.is_none() && !self.called_back).then_some(self.addr)
    }

    pub fn peer_fingerprint(&self) -> &str {
        &self.peer_fingerprint
    }

    pub fn peer_id(&self) -> InstanceId {
        self.peer_id
    }

    pub fn peer_name(&self) -> &str {
        &self.peer_name
    }

    pub fn peer_os(&self) -> Option<Os> {
        self.peer_os
    }

    pub fn set_peer_os(&mut self, os: Os) {
        self.peer_os = Some(os);
    }

    // What goes wrong reading or writing the stream goes wrong in the
    // connection, which the error says by its type (see `fault`).

    pub async fn request(&mut self, req: &Request) -> anyhow::Result<Response> {
        write_msg(&mut self.stream, req).await.map_err(lost)?;
        let answer: Response = read_msg(&mut self.stream).await.map_err(lost)?;
        Ok(answer.made_plain(Some(req)))
    }

    /// Sends without waiting, for a request followed by raw bytes.
    pub async fn send(&mut self, req: &Request) -> anyhow::Result<()> {
        write_msg(&mut self.stream, req).await.map_err(lost)
    }

    pub async fn recv(&mut self) -> anyhow::Result<Response> {
        let answer: Response = read_msg(&mut self.stream).await.map_err(lost)?;
        Ok(answer.made_plain(None))
    }

    /// Reads up to `buf.len()` raw bytes; 0 means the peer closed.
    pub async fn read_raw(&mut self, buf: &mut [u8]) -> anyhow::Result<usize> {
        self.stream.read(buf).await.map_err(lost)
    }

    /// Ends the connection, so a peer waiting for the rest of a file stops
    /// waiting and discards it. One that hangs reads nothing more, and is
    /// left to notice by itself.
    pub async fn close(&mut self) {
        let _ = timeout(CLOSE_WAIT, self.stream.shutdown()).await;
    }

    pub async fn send_raw(&mut self, bytes: &[u8]) -> anyhow::Result<()> {
        self.stream.write_all(bytes).await.map_err(lost)?;
        self.stream.flush().await.map_err(lost)
    }

    /// Copies exactly `len` raw bytes from the peer into `sink`.
    pub async fn recv_raw(
        &mut self,
        len: u64,
        sink: &mut (impl AsyncWrite + Unpin),
    ) -> anyhow::Result<()> {
        // Only the viewer reads this way, into memory, so whatever fails
        // fails in the connection.
        let copied = tokio::io::copy(&mut (&mut self.stream).take(len), sink).await;
        let copied = copied.map_err(lost)?;
        if copied != len {
            return Err(lost(anyhow!(
                "{} closed the connection after {copied} of {len} bytes",
                self.peer_name
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "client_tests.rs"]
mod tests;
