//! A local link that holds every chunk for a while in each direction, like
//! a network with a long round trip, and that can stop passing anything on,
//! as where the other computer hangs.

use super::Instance;
use project_transfer::net::Connection;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::time::Instant;

pub struct Link {
    pub addr: SocketAddr,
    /// On the way there, and back.
    hangs: [Arc<AtomicBool>; 2],
    /// How long each chunk takes, in milliseconds, there and back.
    takes: [Arc<AtomicU64>; 2],
}

impl Link {
    /// Passes connections on to `to`, each chunk arriving `one_way` late.
    pub async fn start(to: SocketAddr, one_way: Duration) -> Link {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let hangs: [Arc<AtomicBool>; 2] = Default::default();
        let ms = one_way.as_millis() as u64;
        let takes = [ms, ms].map(|ms| Arc::new(AtomicU64::new(ms)));
        let ways: Vec<_> = takes.iter().cloned().zip(hangs.iter().cloned()).collect();
        tokio::spawn(async move {
            while let Ok((inbound, _)) = listener.accept().await {
                let Ok(outbound) = TcpStream::connect(to).await else {
                    continue;
                };
                let _ = inbound.set_nodelay(true);
                let _ = outbound.set_nodelay(true);
                let (ir, iw) = inbound.into_split();
                let (or, ow) = outbound.into_split();
                tokio::spawn(pump(ir, ow, ways[0].clone()));
                tokio::spawn(pump(or, iw, ways[1].clone()));
            }
        });
        Link { addr, hangs, takes }
    }

    /// Every answer takes so long from now on.
    pub fn answers_late(&self, takes: Duration) {
        self.takes[1].store(takes.as_millis() as u64, SeqCst);
    }

    /// Reads and passes on nothing from now on, with every connection open.
    pub fn hang(&self) {
        self.hangs.iter().for_each(|h| h.store(true, SeqCst));
    }

    /// Passes on no answer any more.
    pub fn mute(&self) {
        self.hangs[1].store(true, SeqCst);
    }
}

/// Copies `from` to `to` in order, each chunk leaving as long after it came
/// as it `takes`, until the link `hangs`.
async fn pump(
    mut from: OwnedReadHalf,
    mut to: OwnedWriteHalf,
    (takes, hangs): (Arc<AtomicU64>, Arc<AtomicBool>),
) {
    let (tx, mut rx) = mpsc::unbounded_channel::<(Instant, Vec<u8>)>();
    tokio::spawn(async move {
        while let Some((due, chunk)) = rx.recv().await {
            tokio::time::sleep_until(due).await;
            if to.write_all(&chunk).await.is_err() {
                return;
            }
        }
        let _ = to.shutdown().await;
    });
    let mut buf = vec![0u8; 64 * 1024];
    while let Ok(n) = from.read(&mut buf).await {
        if hangs.load(SeqCst) {
            std::future::pending::<()>().await;
        }
        let delay = Duration::from_millis(takes.load(SeqCst));
        if n == 0
            || tx
                .send((Instant::now() + delay, buf[..n].to_vec()))
                .is_err()
        {
            return;
        }
    }
}

/// Like `Instance::open`, but through `link`.
pub async fn open_through(a: &Instance, b: &Instance, link: &Link) -> Connection {
    let peer = a
        .shared
        .peers
        .read()
        .await
        .iter()
        .find(|p| p.last_address == Some(b.addr))
        .cloned()
        .expect("paired");
    Connection::open_peer(link.addr, &a.shared, &peer)
        .await
        .unwrap()
}
