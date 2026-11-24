//! Where the computer this one runs on usually answers when this one runs in
//! a container or a virtual machine behind NAT, which mDNS doesn't cross;
//! and what answered there, round by round (`Watch`).

use crate::address::{DEFAULT_PORT, is_local};
use crate::discovery::{Discovered, DiscoveryEvent};
use crate::model::InstanceId;
use crate::protocol::PROTOCOL_VERSION;
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

/// What Docker Desktop, Podman and Lima call the computer they run on.
/// Looked up with the system resolver, so hosts file entries count.
pub const NAMES: [&str; 3] = [
    "host.docker.internal",
    "host.containers.internal",
    "host.lima.internal",
];

/// A host that misses this many rounds in a row is gone.
pub const MISSES: u32 = 3;

/// The places to try, on the usual port: what the names resolved to, and
/// the default gateway, which is the host under QEMU and VirtualBox NAT and
/// on a Linux Docker bridge. Only private addresses a call can go to, and
/// none of this computer's own: Docker Desktop names the host itself in its
/// hosts file too.
pub fn targets(resolved: &[IpAddr], gateway: Option<Ipv4Addr>, own: &[IpAddr]) -> Vec<SocketAddr> {
    let mut ips: Vec<IpAddr> = resolved
        .iter()
        .copied()
        .chain(gateway.map(IpAddr::V4))
        .map(|ip| ip.to_canonical())
        .filter(|ip| is_local(*ip) && !ip.is_loopback() && !ip.is_unspecified())
        // Meaningless without the interface it belongs to.
        .filter(|ip| !matches!(ip, IpAddr::V6(v6) if v6.is_unicast_link_local()))
        .filter(|ip| !own.contains(ip))
        .collect();
    // IPv4 first, as that is what the platforms forward.
    ips.sort();
    ips.dedup();
    ips.into_iter()
        .map(|ip| SocketAddr::new(ip, DEFAULT_PORT))
        .collect()
}

/// Who answered where, as the rounds of probes go.
#[derive(Default)]
pub struct Watch {
    at: BTreeMap<SocketAddr, Seen>,
    listed: BTreeMap<InstanceId, Discovered>,
}

struct Seen {
    id: InstanceId,
    name: String,
    /// Rounds in a row without an answer.
    misses: u32,
}

impl Watch {
    /// Takes in one round: each address tried, with the id and name of what
    /// answered there, if anything. Returns what changed, as discovery
    /// would say it: a host is found when it first answers or its name or
    /// addresses change, and lost after `MISSES` rounds without an answer
    /// at any of its addresses.
    pub fn round(
        &mut self,
        answers: &[(SocketAddr, Option<(InstanceId, String)>)],
    ) -> Vec<DiscoveryEvent> {
        for seen in self.at.values_mut() {
            seen.misses += 1;
        }
        for (addr, answer) in answers {
            if let Some((id, name)) = answer {
                let (id, name) = (*id, name.clone());
                self.at.insert(
                    *addr,
                    Seen {
                        id,
                        name,
                        misses: 0,
                    },
                );
            }
        }
        self.at.retain(|_, seen| seen.misses < MISSES);
        let mut now: BTreeMap<InstanceId, Discovered> = BTreeMap::new();
        for (addr, seen) in &self.at {
            let d = now.entry(seen.id).or_insert_with(|| Discovered {
                id: seen.id,
                name: seen.name.clone(),
                addrs: Vec::new(),
                version: PROTOCOL_VERSION,
                via: None,
            });
            d.addrs.push(*addr);
        }
        let lost = self.listed.keys().filter(|id| !now.contains_key(id));
        let mut events: Vec<DiscoveryEvent> = lost.map(|id| DiscoveryEvent::Lost(*id)).collect();
        let changed = now.values().filter(|d| self.listed.get(&d.id) != Some(d));
        events.extend(changed.cloned().map(DiscoveryEvent::Found));
        self.listed = now;
        events
    }

    /// The hosts listed now, each with the addresses it answers at.
    pub fn hosts(&self) -> impl Iterator<Item = &Discovered> {
        self.listed.values()
    }

    /// Whether no host is listed.
    pub fn is_empty(&self) -> bool {
        self.listed.is_empty()
    }
}

#[cfg(test)]
#[path = "hosts_tests.rs"]
mod tests;
