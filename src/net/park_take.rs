//! Calling a guest through the newest connection it keeps parked here.

use super::{ANSWER_WAIT, Parking, Slot};
use crate::model::InstanceId;
use crate::net::Shared;
use crate::net::client::Io;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::sync::oneshot;
use tokio::time::{Instant, timeout};
use tracing::debug;

/// How long a call back that finds none left waits for the guest to park
/// the next, when one of its own was just used.
const REPARK_WAIT: Duration = Duration::from_secs(2);

impl Parking {
    /// Takes the newest connection `id` keeps here, and returns it once the
    /// guest has answered the call, with where it came from. With
    /// `fingerprint`, only one from whoever holds those keys.
    pub(in crate::net) async fn take(
        &self,
        shared: &Shared,
        id: InstanceId,
        fingerprint: Option<&str>,
    ) -> Option<(Box<dyn Io>, SocketAddr)> {
        let fits =
            |s: &Slot| s.guest.id == id && fingerprint.is_none_or(|f| s.guest.fingerprint == f);
        loop {
            let slot = self.next(id, &fits).await?;
            self.left(shared, id);
            let (handover, handed) = oneshot::channel();
            if slot.call.send(handover).is_err() {
                // Its keeper let go of it just now.
                continue;
            }
            // Its keeper may be waiting for the answer to a ping first.
            if let Ok(Ok(stream)) = timeout(2 * ANSWER_WAIT + Duration::from_secs(1), handed).await
            {
                return Some((stream, slot.from));
            }
            // The older ones are no likelier to answer, and each try is slow.
            debug!(
                "{} did not answer a call back, so its others here go too",
                slot.guest.name
            );
            self.pool().slots.retain(|s| !fits(s));
            self.left(shared, id);
            return None;
        }
    }

    /// The newest slot that `fits`, out of the pool. When there is none but
    /// the guest had one used just now, waits a little for it to park again.
    async fn next(&self, id: InstanceId, fits: &impl Fn(&Slot) -> bool) -> Option<Slot> {
        let until = Instant::now() + REPARK_WAIT;
        loop {
            let arrived = self.arrived.notified();
            tokio::pin!(arrived);
            arrived.as_mut().enable();
            let used = {
                let mut pool = self.pool();
                if let Some(i) = pool.slots.iter().rposition(fits) {
                    pool.used.insert(id, Instant::now());
                    return Some(pool.slots.remove(i));
                }
                pool.used
                    .get(&id)
                    .is_some_and(|at| at.elapsed() < REPARK_WAIT)
            };
            if !used || tokio::time::timeout_at(until, arrived).await.is_err() {
                return None;
            }
        }
    }
}
