//! The guest's side of parking (`park`): keeping connections open on a host
//! that can't call this computer, and answering the host's calls through
//! them as if they had come in directly.

use super::client::Connection;
use super::park::{ANSWER_WAIT, PER_GUEST, SIGNAL_MAX};
use super::server::{Side, connection};
use super::{Shared, tls};
use crate::model::InstanceId;
use crate::protocol::{Parked as Signal, Request, Response, read_msg_limited, write_msg};
use anyhow::{Context, anyhow, bail};
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::task::{AbortHandle, JoinSet};
use tokio::time::timeout;
use tokio_rustls::TlsAcceptor;
use tracing::{debug, info};

/// The host pings every 30 seconds; silence this long means it is gone.
const SILENCE: Duration = Duration::from_secs(75);
/// Between attempts while the host doesn't answer, doubling up to the last.
const FIRST_RETRY: Duration = Duration::from_secs(1);
const LAST_RETRY: Duration = Duration::from_secs(15);

/// Keeps connections parked on one host until dropped. Sessions the host
/// started through them carry on.
pub struct Parker {
    task: AbortHandle,
    parked: Arc<AtomicUsize>,
}

impl Parker {
    /// Parks on the computer `host` at `addr`. `trouble` is told whenever a
    /// parked connection ends some other way than being called through.
    /// Call it within the runtime.
    pub fn start(
        shared: &Shared,
        addr: SocketAddr,
        host: InstanceId,
        trouble: Arc<Notify>,
    ) -> anyhow::Result<Parker> {
        let acceptor = TlsAcceptor::from(Arc::new(tls::server_config(&shared.identity)?));
        let parked = Arc::new(AtomicUsize::new(0));
        let keeper = Keeper {
            shared: shared.clone(),
            acceptor,
            addr,
            host,
            parked: parked.clone(),
        };
        let task = tokio::spawn(keeper.run(trouble)).abort_handle();
        Ok(Parker { task, parked })
    }

    /// How many connections are parked right now.
    pub fn parked(&self) -> usize {
        self.parked.load(Ordering::Relaxed)
    }
}

impl Drop for Parker {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[derive(Clone)]
struct Keeper {
    shared: Shared,
    acceptor: TlsAcceptor,
    addr: SocketAddr,
    host: InstanceId,
    parked: Arc<AtomicUsize>,
}

/// A host that lets go of a connection sooner than this didn't really keep
/// it, so the next try waits as after a refusal.
const KEPT: Duration = Duration::from_secs(5);

/// Why a parked connection ended, other than being called through.
struct Trouble {
    /// Whether the host took it at all.
    parked: bool,
    /// Whether the host kept it a while; then calling again at once is fine.
    kept: bool,
    error: anyhow::Error,
}

impl Keeper {
    async fn run(self, trouble: Arc<Notify>) {
        // Aborting this task drops the set, which closes every one parked.
        let mut set = JoinSet::new();
        let mut retry = FIRST_RETRY;
        loop {
            while set.len() < PER_GUEST {
                set.spawn(self.clone().park_one());
            }
            let Some(ended) = set.join_next().await else {
                continue;
            };
            match ended {
                Ok(Ok(())) => retry = FIRST_RETRY,
                Ok(Err(t)) => {
                    if t.kept {
                        retry = FIRST_RETRY;
                    }
                    if t.parked {
                        debug!("a connection parked on {} ended: {:#}", self.addr, t.error);
                    } else {
                        debug!(
                            "could not park a connection on {}: {:#}",
                            self.addr, t.error
                        );
                    }
                    trouble.notify_one();
                    tokio::time::sleep(retry).await;
                    retry = (retry * 2).min(LAST_RETRY);
                }
                Err(e) => debug!("parking on {} stopped: {e}", self.addr),
            }
        }
    }

    /// Parks one connection and waits for the host to call through it.
    async fn park_one(self) -> Result<(), Trouble> {
        let mut conn = self.park().await.map_err(|error| Trouble {
            parked: false,
            kept: false,
            error,
        })?;
        let (count, since) = (Count::up(&self.parked), tokio::time::Instant::now());
        let called = wait_for_call(&mut conn).await;
        drop(count);
        called.map_err(|error| Trouble {
            parked: true,
            kept: since.elapsed() >= KEPT,
            error,
        })?;
        let (shared, acceptor, host) = (self.shared, self.acceptor, self.addr);
        tokio::spawn(async move {
            // The host's own computer runs the session, as if it had dialled.
            match connection(&shared, acceptor, conn.stream, host, Side::CalledBack).await {
                Ok(()) => debug!("the call back through {host} ended"),
                Err(e) => info!("the call back through {host} ended: {e:#}"),
            }
        });
        Ok(())
    }

    async fn park(&self) -> anyhow::Result<Connection> {
        let mut conn = Connection::open(self.addr, &self.shared).await?;
        if conn.peer_id() != self.host {
            bail!("another computer answers at {} now", self.addr);
        }
        let reply = timeout(ANSWER_WAIT, conn.request(&Request::Park))
            .await
            .map_err(|_| anyhow!("no answer within 5 seconds"))??;
        match reply {
            Response::Ok => Ok(conn),
            Response::Refused { reason } => bail!("{} refused: {reason}", conn.peer_name()),
            other => bail!("{} answered {other:?}", conn.peer_name()),
        }
    }
}

/// Answers the host's pings until it calls.
async fn wait_for_call(conn: &mut Connection) -> anyhow::Result<()> {
    loop {
        let signal: Signal = timeout(SILENCE, read_msg_limited(&mut conn.stream, SIGNAL_MAX))
            .await
            .context("the host went silent")??;
        if signal == Signal::Here {
            bail!("the host answered when nothing was asked");
        }
        write_msg(&mut conn.stream, &Signal::Here).await?;
        if signal == Signal::Call {
            return Ok(());
        }
    }
}

/// Counts a connection as parked while it lives.
struct Count(Arc<AtomicUsize>);

impl Count {
    fn up(n: &Arc<AtomicUsize>) -> Count {
        n.fetch_add(1, Ordering::Relaxed);
        Count(n.clone())
    }
}

impl Drop for Count {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}
