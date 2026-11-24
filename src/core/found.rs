//! Other computers this one has found: on the network with mDNS, added by
//! address, at a host's usual address (`search`), or parking connections
//! here (`net::park`).

use super::sightings::Source;
use super::{Core, lock};
use crate::address::parse_address;
use crate::discovery::{Discovered, Discovery, DiscoveryEvent};
use crate::model::InstanceId;
use crate::net::Connection;
use crate::protocol::{PROTOCOL_VERSION, Reachable};
use anyhow::{anyhow, bail};

impl Core {
    /// mDNS is a convenience; without it "Add by address" still works.
    pub(super) fn start_discovery(&self, name: &str, me: InstanceId, port: u16, ipv6: bool) {
        let (tx, rx) = std::sync::mpsc::channel();
        match Discovery::start(me, name, port, ipv6, tx) {
            Ok(d) => *lock(&self.discovery) = Some(d),
            Err(e) => {
                self.ui.warn(format!(
                    "Could not look for other computers on this network ({e:#}). Use Add by \
                     address instead."
                ));
                return;
            }
        }
        // Ends when discovery stops and closes the channel.
        let sight = self.sight.clone();
        std::thread::spawn(move || {
            while let Ok(ev) = rx.recv() {
                sight.apply(Source::Network, ev);
            }
        });
    }

    /// What mDNS sees. Outside the runtime only, as it waits for the lock on
    /// `found`.
    #[cfg(test)]
    pub(super) fn discovery_event(&self, ev: DiscoveryEvent) {
        self.sight.apply(Source::Network, ev);
    }

    /// A computer behind NAT parks connections here, or has kept none for a
    /// while: listed while it does, so pairing can start from here too.
    pub(super) fn parked(&self, id: InstanceId, name: Option<String>) {
        let ev = match name {
            Some(name) => DiscoveryEvent::Found(Discovered {
                id,
                name,
                addrs: Vec::new(),
                version: PROTOCOL_VERSION,
                via: None,
            }),
            None => DiscoveryEvent::Lost(id),
        };
        let _ = self.sightings.send((Source::Parked, ev));
    }

    /// Lists the computers the paired `relay` says it can pass connections
    /// to, replacing what it said before. Only in the list: `found` is where
    /// this computer itself sees others, and it can't reach these.
    pub(super) fn reachable_through(&self, relay: InstanceId, reachable: Vec<Reachable>) {
        self.ui.update(|s| {
            let before = std::mem::take(&mut s.discovered);
            let (said, mut kept): (Vec<_>, Vec<_>) =
                before.into_iter().partition(|d| d.via == Some(relay));
            for r in reachable {
                let seen_here = kept.iter().any(|d| d.id == r.id && d.via.is_none());
                if r.id == s.me.id || r.id == relay || seen_here {
                    continue;
                }
                // Listed once, through whichever paired computer said so last.
                kept.retain(|d| d.id != r.id);
                // Polls repeat every few seconds; log only news.
                if !said.iter().any(|d| d.id == r.id) {
                    let by = s
                        .peer(relay)
                        .map_or(relay.to_string(), |p| p.peer.name.clone());
                    tracing::info!("found {} ({}) through {by}", r.name, r.id);
                }
                kept.push(Discovered {
                    id: r.id,
                    name: r.name,
                    addrs: Vec::new(),
                    version: PROTOCOL_VERSION,
                    via: Some(relay),
                });
            }
            s.discovered = kept;
        });
    }

    pub(super) async fn add_by_address(self, text: String) {
        let result = async {
            let addr = parse_address(&text).map_err(|e| anyhow!(e))?;
            let mut conn = Connection::open(addr, &self.shared).await?;
            conn.close().await;
            if conn.peer_id() == self.shared.settings.read().await.id {
                bail!("{addr} is this computer. Enter the other computer's address.");
            }
            Ok(Discovered {
                id: conn.peer_id(),
                name: conn.peer_name().to_string(),
                addrs: vec![addr],
                version: PROTOCOL_VERSION,
                via: None,
            })
        }
        .await;
        match result {
            Ok(d) => {
                let text = format!("Found {} at {}.", d.name, d.addrs[0]);
                self.ui.update(|s| s.address_error = None);
                let _ = self
                    .sightings
                    .send((Source::Network, DiscoveryEvent::Found(d)));
                self.ui.info(text);
            }
            Err(e) => {
                let why = format!("{e:#}");
                self.ui.update(|s| s.address_error = Some(why.clone()));
                self.ui
                    .error(format!("Could not add {}: {why}", text.trim()));
            }
        }
    }
}
