//! What paired computers say they run for this one: asked for, and kept
//! as each last said it. The control API lists and picks commands from it.

use super::{Core, lock};
use crate::control::commands::{ASK_WAIT, LEFT_ALONE, Offered};
use crate::model::InstanceId;
use crate::protocol::{RemoteCommand, Request, Response};
use anyhow::bail;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// The computers that didn't answer when last asked, and when that was.
#[derive(Clone, Default)]
pub(super) struct Silences(Arc<Mutex<HashMap<InstanceId, Instant>>>);

impl Silences {
    pub(super) fn note(&self, id: InstanceId, now: Instant) {
        lock(&self.0).insert(id, now);
    }

    pub(super) fn left_alone(&self, id: InstanceId, now: Instant) -> bool {
        let at = lock(&self.0).get(&id).copied();
        at.is_some_and(|at| now.saturating_duration_since(at) < LEFT_ALONE)
    }

    pub(super) fn answered(&self, id: InstanceId) {
        lock(&self.0).remove(&id);
    }
}

/// A paired computer that didn't say what it runs for this one.
pub(super) struct Silent {
    pub(super) id: InstanceId,
    pub(super) name: String,
    pub(super) reason: String,
}

impl Core {
    /// Asks paired computers what they run for this one, and says which
    /// didn't answer. `quickly` leaves out those that didn't a moment ago.
    pub(super) async fn ask_around(&self, quickly: bool) -> Vec<Silent> {
        let peers: Vec<(InstanceId, String)> = {
            let peers = self.shared.peers.read().await;
            peers.iter().map(|p| (p.id, p.name.clone())).collect()
        };
        let asking: Vec<_> = peers
            .iter()
            .map(|(id, _)| {
                if quickly && self.silences.left_alone(*id, Instant::now()) {
                    return None;
                }
                let (core, id) = (self.clone(), *id);
                Some(tokio::spawn(async move {
                    let asked = tokio::time::timeout(ASK_WAIT, core.ask_offer(id)).await;
                    // Noted here, not by whoever waits: a program whose
                    // time ran out first has stopped waiting by now.
                    if !matches!(asked, Ok(Ok(()))) {
                        core.silences.note(id, Instant::now());
                    }
                    asked
                }))
            })
            .collect();
        let mut silent = Vec::new();
        for ((id, name), asked) in peers.into_iter().zip(asking) {
            let Some(asked) = asked else {
                let reason = "It didn't answer a moment ago, so it wasn't asked again.".into();
                silent.push(Silent { id, name, reason });
                continue;
            };
            let reason = match asked.await {
                Ok(Ok(Ok(()))) => continue,
                Ok(Ok(Err(e))) => format!("{e:#}"),
                Ok(Err(_)) => format!("It didn't answer within {} seconds.", ASK_WAIT.as_secs()),
                Err(e) => format!("Asking it stopped: {e}"),
            };
            silent.push(Silent { id, name, reason });
        }
        silent
    }

    /// Asks `peer` what it runs for this computer, and remembers it.
    async fn ask_offer(&self, peer: InstanceId) -> anyhow::Result<()> {
        let mut conn = self.connect(peer).await?;
        let offered = match conn.request(&Request::Status).await? {
            Response::Status {
                remote_commands, ..
            } => remote_commands,
            Response::Refused { reason } => bail!("{reason}"),
            _ => None,
        };
        conn.close().await;
        self.offers(peer, offered);
        Ok(())
    }

    /// Records what `peer` just said it runs for this computer; None when
    /// its version runs nothing for anyone.
    pub(super) fn offers(&self, peer: InstanceId, commands: Option<Vec<RemoteCommand>>) {
        self.silences.answered(peer);
        self.ui.update(|s| {
            let had = s.remote_commands.get(&peer);
            if had != commands.as_ref() {
                match commands {
                    Some(list) => s.remote_commands.insert(peer, list),
                    None => s.remote_commands.remove(&peer),
                };
            }
        });
    }

    /// What paired computers last said they run for this one.
    pub(super) fn known_offers(&self) -> Vec<Offered> {
        let s = self.ui.lock();
        let mut all = Vec::new();
        // In the order the computers are listed, so a list reads the same
        // from one call to the next.
        for v in &s.peers {
            let known = s.remote_commands.get(&v.peer.id);
            for c in known.into_iter().flatten() {
                all.push(Offered {
                    computer: v.peer.id,
                    computer_name: v.peer.name.clone(),
                    command: c.clone(),
                });
            }
        }
        all
    }
}
