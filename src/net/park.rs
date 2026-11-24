//! Connections that computers behind NAT keep open here, so this computer
//! can call them back. Nothing can dial such a guest, and often nothing even
//! tells this computer its address. So the guest opens a connection, says
//! hello and asks to park it (`Request::Park`); this computer keeps it and
//! pings it now and then. To call the guest, it signals the connection and
//! runs an ordinary client session inside, checked like a direct one.

use super::client::Io;
use super::{NetEvent, Shared};
use crate::model::InstanceId;
use crate::protocol::{Parked as Signal, Response, read_msg_limited, write_msg};
use anyhow::bail;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWrite};
use tokio::sync::{Notify, oneshot};
use tokio::time::{Instant, timeout};
use tracing::debug;

#[path = "park_take.rs"]
mod take;

/// Often enough that NATs and port forwarders, which close connections left
/// idle for a few minutes, keep these open.
pub(super) const PING_EVERY: Duration = Duration::from_secs(30);
/// The guest answers at once; one that stays silent this long is gone.
pub(super) const ANSWER_WAIT: Duration = Duration::from_secs(5);
/// Each guest keeps this many here and replaces each one used, so a call
/// back never waits for the next to arrive.
pub(super) const PER_GUEST: usize = 2;
/// Strangers may park too, so that pairing can start from here; this caps
/// what they can hold open.
pub(super) const IN_TOTAL: usize = 32;
/// A guest with none parked for this long is no longer listed. It parks a
/// new one as soon as one is used, well within this.
const GONE_AFTER: Duration = Duration::from_secs(10);
/// Signals are a few bytes.
pub(super) const SIGNAL_MAX: u32 = 1024;

/// Who parked a connection, as its hello and certificate said.
#[derive(Clone, Debug)]
pub(super) struct Guest {
    pub id: InstanceId,
    pub name: String,
    pub fingerprint: String,
    /// Paired when it parked. Strangers make way for paired guests.
    pub paired: bool,
}

impl Guest {
    fn is(&self, other: &Guest) -> bool {
        self.id == other.id && self.fingerprint == other.fingerprint
    }
}

/// Sent to the task keeping a parked connection, to get the connection once
/// the guest has answered the call.
type Handover = oneshot::Sender<Box<dyn Io>>;

struct Slot {
    key: u64,
    guest: Guest,
    from: SocketAddr,
    call: oneshot::Sender<Handover>,
}

#[derive(Default)]
struct Pool {
    next: u64,
    /// Oldest first.
    slots: Vec<Slot>,
    /// When each guest last had one used, until it is no longer listed.
    used: HashMap<InstanceId, Instant>,
}

impl Pool {
    /// The slot that has to go for `guest` to park one more: its own oldest
    /// once it has as many as it may, or a stranger's when all are taken and
    /// `guest` is paired. Err when there is no room for it.
    fn evictee(&self, guest: &Guest) -> Result<Option<usize>, ()> {
        // A stranger can claim any id, so its certificate is what counts.
        let stranger = |s: &Slot| !guest.paired && !s.guest.paired;
        let own =
            |s: &Slot| s.guest.is(guest) || stranger(s) && s.guest.fingerprint == guest.fingerprint;
        if self.slots.iter().filter(|s| own(s)).count() >= PER_GUEST {
            return Ok(self.slots.iter().position(own));
        }
        if self.slots.len() < IN_TOTAL {
            return Ok(None);
        }
        if !guest.paired {
            return Err(());
        }
        let stranger = self.slots.iter().position(|s| !s.guest.paired);
        stranger.map(Some).ok_or(())
    }
}

/// The connections parked here. Cheap to clone.
#[derive(Clone, Default)]
pub struct Parking {
    pool: Arc<Mutex<Pool>>,
    /// Told of each one parked, for call backs waiting for one.
    arrived: Arc<Notify>,
}

impl Parking {
    fn pool(&self) -> MutexGuard<'_, Pool> {
        self.pool.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Whether a connection `guest` asks to park would be kept.
    pub(super) fn room_for(&self, guest: &Guest) -> bool {
        self.pool().evictee(guest).is_ok()
    }

    /// Whether the computer `id` with `fingerprint` keeps one here.
    pub(super) fn holds(&self, id: InstanceId, fingerprint: &str) -> bool {
        let pool = self.pool();
        let mut slots = pool.slots.iter();
        slots.any(|s| s.guest.id == id && s.guest.fingerprint == fingerprint)
    }

    fn has(&self, id: InstanceId) -> bool {
        self.pool().slots.iter().any(|s| s.guest.id == id)
    }

    /// How many connections `id` keeps here.
    #[cfg(test)]
    pub(super) fn count(&self, id: InstanceId) -> usize {
        self.pool()
            .slots
            .iter()
            .filter(|s| s.guest.id == id)
            .count()
    }

    /// Keeps `stream` from `guest`, which came from `from`, until a call
    /// back takes it, a newer one replaces it, or it closes.
    pub(super) async fn keep(
        &self,
        shared: &Shared,
        guest: Guest,
        from: SocketAddr,
        mut stream: Box<dyn Io>,
    ) {
        let (call, mut called) = oneshot::channel::<Handover>();
        let (key, evicted) = {
            let mut pool = self.pool();
            let Ok(evictee) = pool.evictee(&guest) else {
                debug!("no room to keep a connection {} parked", guest.name);
                return;
            };
            // Its keeper sees the call end and closes it.
            let evicted = evictee.map(|i| pool.slots.remove(i).guest.id);
            pool.next += 1;
            let key = pool.next;
            let slot = Slot {
                key,
                guest: guest.clone(),
                from,
                call,
            };
            pool.slots.push(slot);
            // Under the lock, so the news can't overtake a timer's in `left`.
            let (id, name) = (guest.id, guest.name.clone());
            let _ = shared.events.send(NetEvent::Parked { id, name });
            (key, evicted)
        };
        self.arrived.notify_waiters();
        if let Some(id) = evicted {
            self.left(shared, id);
        }
        debug!("{} parked a connection from {from}", guest.name);
        let mut ping_at = Instant::now() + PING_EVERY;
        let why = loop {
            let mut byte = [0u8; 1];
            tokio::select! {
                handover = &mut called => {
                    let Ok(handover) = handover else {
                        break "a newer one took its place".to_string();
                    };
                    match exchange(&mut stream, Signal::Call).await {
                        Ok(()) => {
                            // Whoever called took the slot already.
                            let _ = handover.send(stream);
                            return;
                        }
                        Err(e) => break format!("it did not answer a call: {e:#}"),
                    }
                }
                _ = tokio::time::sleep_until(ping_at) => {
                    if let Err(e) = exchange(&mut stream, Signal::Ping).await {
                        break format!("it did not answer a ping: {e:#}");
                    }
                    ping_at = Instant::now() + PING_EVERY;
                }
                // The guest speaks only when spoken to, so this is the end.
                _ = stream.read(&mut byte) => break "it closed the connection".to_string(),
            }
        };
        debug!("let go of a connection {} parked: {why}", guest.name);
        self.pool().slots.retain(|s| s.key != key);
        self.left(shared, guest.id);
    }

    /// Lists `id` as gone once it has kept none here for a while.
    fn left(&self, shared: &Shared, id: InstanceId) {
        if self.has(id) {
            return;
        }
        let (this, events) = (self.clone(), shared.events.clone());
        tokio::spawn(async move {
            tokio::time::sleep(GONE_AFTER).await;
            // Under the lock, so this can't overtake the news of a new one.
            let mut pool = this.pool();
            if !pool.slots.iter().any(|s| s.guest.id == id) {
                pool.used.remove(&id);
                let _ = events.send(NetEvent::Unparked(id));
            }
        });
    }
}

/// Answers a request to park a connection that came `direct`ly from
/// `guest`: Ok and who asked when this computer keeps it, else a refusal
/// the guest only logs before it tries again.
pub(super) async fn admit<S: AsyncWrite + Unpin>(
    shared: &Shared,
    stream: &mut S,
    guest: Guest,
    direct: bool,
) -> anyhow::Result<Option<Guest>> {
    let reason = if !direct {
        "Only a connection made straight to this computer can be parked."
    } else if !shared.parked.room_for(&guest) {
        "This computer keeps too many connections open already."
    } else {
        write_msg(stream, &Response::Ok).await?;
        return Ok(Some(guest));
    };
    debug!(
        "did not keep a connection {} asked to park: {reason}",
        guest.name
    );
    let reason = reason.to_string();
    write_msg(stream, &Response::Refused { reason }).await?;
    Ok(None)
}

/// Sends `signal` and waits for the guest to answer it.
async fn exchange(stream: &mut Box<dyn Io>, signal: Signal) -> anyhow::Result<()> {
    write_msg(stream, &signal).await?;
    match timeout(ANSWER_WAIT, read_msg_limited(stream, SIGNAL_MAX)).await {
        Ok(Ok(Signal::Here)) => Ok(()),
        Ok(Ok(other)) => bail!("it answered {other:?}"),
        Ok(Err(e)) => Err(e),
        Err(_) => bail!("no answer within 5 seconds"),
    }
}
