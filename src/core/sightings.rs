//! Where this computer sees each other one: on the network, where a host
//! usually is, or through a connection the other one parks here. Each source
//! comes and goes on its own; the list and `found` show what they add up to.

use super::{UiState, lock, state::StateHandle};
use crate::discovery::{Discovered, DiscoveryEvent};
use crate::model::InstanceId;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::sync::RwLock;
use tracing::info;

/// Where a computer was seen. Its name comes from the first of these that
/// sees it, as mDNS names it the way it announces itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Source {
    /// mDNS, or added by address.
    Network,
    /// Where a host usually is (`hosts`).
    Probe,
    /// A connection it keeps parked here.
    Parked,
}

/// What each source says about each computer.
#[derive(Default)]
pub(super) struct Sightings(HashMap<InstanceId, Vec<(Source, Discovered)>>);

impl Sightings {
    /// Takes in what `source` says; returns the id it is about and how that
    /// computer is listed now, if at all, with the addresses of every source.
    pub(super) fn apply(
        &mut self,
        source: Source,
        ev: DiscoveryEvent,
    ) -> (InstanceId, Option<Discovered>) {
        let id = match &ev {
            DiscoveryEvent::Found(d) => d.id,
            DiscoveryEvent::Lost(id) => *id,
        };
        let said = self.0.entry(id).or_default();
        said.retain(|(s, _)| *s != source);
        if let DiscoveryEvent::Found(d) = ev {
            said.push((source, d));
            said.sort_by_key(|(s, _)| *s);
        }
        let now = said.split_first().map(|((_, first), rest)| {
            let mut d = first.clone();
            for addr in rest.iter().flat_map(|(_, other)| &other.addrs) {
                if !d.addrs.contains(addr) {
                    d.addrs.push(*addr);
                }
            }
            d
        });
        if now.is_none() {
            self.0.remove(&id);
        }
        (id, now)
    }
}

/// Keeps `found` and the list in step with the sightings. Cheap to clone.
#[derive(Clone)]
pub(super) struct Sight {
    all: Arc<Mutex<Sightings>>,
    found: Arc<RwLock<HashMap<InstanceId, Vec<SocketAddr>>>>,
    ui: StateHandle,
}

impl Sight {
    pub(super) fn new(
        found: Arc<RwLock<HashMap<InstanceId, Vec<SocketAddr>>>>,
        ui: StateHandle,
    ) -> Sight {
        Sight {
            all: Default::default(),
            found,
            ui,
        }
    }

    /// Waits for the lock on `found`, so it must run outside the runtime.
    pub(super) fn apply(&self, source: Source, ev: DiscoveryEvent) {
        // Held throughout, so two sources can't leave `found` and the list
        // out of step with each other.
        let mut all = lock(&self.all);
        let (id, now) = all.apply(source, ev);
        let was = match &now {
            Some(d) => self.found.blocking_write().insert(id, d.addrs.clone()),
            None => self.found.blocking_write().remove(&id),
        };
        if was.is_some() && now.is_none() {
            info!("{id} left the network");
        }
        self.ui.update(|s| list(s, id, now));
    }
}

fn list(s: &mut UiState, id: InstanceId, now: Option<Discovered>) {
    let known = s.discovered.iter().position(|x| x.id == id);
    let Some(d) = now else {
        s.discovered.retain(|x| x.id != id);
        return;
    };
    // Sources repeat themselves; log only news.
    let news = known.is_none_or(|i| {
        let x = &s.discovered[i];
        x.name != d.name || x.addrs != d.addrs || x.via.is_some()
    });
    if news && d.addrs.is_empty() {
        info!(
            "found {} ({}), which keeps a connection open here",
            d.name, d.id
        );
    } else if news {
        info!("found {} ({}) at {:?}", d.name, d.id, d.addrs);
    }
    // In place, so the list doesn't reorder as sources repeat themselves.
    match known {
        Some(i) => s.discovered[i] = d,
        None => s.discovered.push(d),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::PROTOCOL_VERSION;

    fn seen(id: InstanceId, name: &str, addrs: &[&str]) -> Discovered {
        Discovered {
            id,
            name: name.into(),
            addrs: addrs.iter().map(|a| a.parse().unwrap()).collect(),
            version: PROTOCOL_VERSION,
            via: None,
        }
    }

    #[test]
    fn sources_add_up_and_each_leaves_on_its_own() {
        let mut all = Sightings::default();
        let id = uuid::Uuid::new_v4();
        let parked = seen(id, "Container", &[]);
        let probed = seen(id, "Container", &["10.0.2.15:47820"]);
        let announced = seen(id, "Container Calm Fox", &["172.17.0.2:47820"]);
        let found = DiscoveryEvent::Found;
        assert_eq!(
            all.apply(Source::Parked, found(parked)).1.unwrap().addrs,
            []
        );
        let (_, now) = all.apply(Source::Probe, found(probed.clone()));
        assert_eq!(now, Some(probed.clone()));
        // mDNS names it, and its addresses come first.
        let (_, now) = all.apply(Source::Network, found(announced));
        let both = seen(
            id,
            "Container Calm Fox",
            &["172.17.0.2:47820", "10.0.2.15:47820"],
        );
        assert_eq!(now, Some(both));
        let (_, now) = all.apply(Source::Network, DiscoveryEvent::Lost(id));
        assert_eq!(now, Some(probed));
        assert!(
            all.apply(Source::Probe, DiscoveryEvent::Lost(id))
                .1
                .is_some()
        );
        assert_eq!(
            all.apply(Source::Parked, DiscoveryEvent::Lost(id)),
            (id, None)
        );
        assert!(all.0.is_empty());
    }
}
