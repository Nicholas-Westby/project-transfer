//! The request that a continuous push or pull keeps open on the other
//! computer, over a connection of its own (`net::continuous`): by it that
//! computer shows that it is on, and says when its user stops it, when it may
//! no longer go on and, for a pull, when files change there.

use crate::core::Core;
use crate::net::lost;
use crate::transfer::continuous::{Cannot, Order, OverThere, There, on, read};
use anyhow::anyhow;
use std::time::Duration;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio::time::{sleep, sleep_until, timeout};
use tokio_util::sync::{CancellationToken, DropGuard};

/// How long a request is held there, in seconds.
const HELD: u32 = 20;
/// How much longer than that an answer can take.
const LATE: Duration = Duration::from_secs(15);
/// How much longer each wait is before the other computer is tried again.
const TRIES: [u32; 5] = [1, 2, 4, 8, 15];

/// What is heard over it.
#[derive(Debug)]
pub(super) enum Heard {
    /// Files changed there, or how it notices that they do.
    There(There),
    /// The computer can't be reached. It is tried again until it can.
    Lost,
    Back,
    /// It is over: the error is an `OverThere` or a `Cannot`.
    Over(anyhow::Error),
}

pub(super) struct Hold {
    heard: UnboundedReceiver<Heard>,
    _stop: DropGuard,
}

impl Hold {
    /// Begins from what the other computer last said.
    pub(super) fn start(core: &Core, order: &Order, there: There) -> Hold {
        let (tell, heard) = mpsc::unbounded_channel();
        let stop = CancellationToken::new();
        let (core, order, until) = (core.clone(), order.clone(), stop.clone());
        tokio::spawn(async move {
            tokio::select! {
                () = core.hold(&order, there, tell) => {}
                () = until.cancelled() => {}
            }
        });
        Hold {
            heard,
            _stop: stop.drop_guard(),
        }
    }

    /// The next word from there. None once it is over.
    pub(super) async fn heard(&mut self) -> Option<Heard> {
        self.heard.recv().await
    }
}

impl Core {
    async fn hold(&self, order: &Order, mut there: There, tell: UnboundedSender<Heard>) {
        let mut tried = 0;
        loop {
            let e = match self.held(order, &mut there, &mut tried, &tell).await {
                Ok(never) => match never {},
                Err(e) => e,
            };
            if e.is::<OverThere>() || e.is::<Cannot>() {
                let _ = tell.send(Heard::Over(e));
                return;
            }
            tracing::debug!("a continuous transfer lost the other computer: {e:#}");
            // The first time says nothing: it is often back at once.
            if tried == 1 {
                let _ = tell.send(Heard::Lost);
            }
            let wait = TRIES[tried.min(TRIES.len() - 1)];
            tried += 1;
            sleep(self.continuous.pace.again * wait).await;
        }
    }

    /// Asks again and again over one connection. `tried` counts the
    /// connections in a row that brought no answer.
    async fn held(
        &self,
        order: &Order,
        there: &mut There,
        tried: &mut usize,
        tell: &UnboundedSender<Heard>,
    ) -> anyhow::Result<std::convert::Infallible> {
        let mut conn = self.connect(order.peer).await?;
        let mut wait = 0;
        // A computer that always has news keeps this one no busier than that.
        let apart = self.continuous.pace.again / 2;
        loop {
            let ask = on(&self.shared, order, there.seen, wait).await;
            let within = Duration::from_secs(wait.into()) + LATE;
            let next = tokio::time::Instant::now() + apart;
            let answer = timeout(within, conn.request(&ask)).await;
            let answer = answer.map_err(|_| lost(anyhow!("It doesn't answer any more.")))??;
            let now = read(&conn, answer)?;
            if std::mem::take(tried) > 1 {
                let _ = tell.send(Heard::Back);
            }
            if std::mem::replace(there, now) != now {
                let _ = tell.send(Heard::There(now));
            }
            if wait > 0 {
                sleep_until(next).await;
            }
            wait = HELD;
        }
    }
}
