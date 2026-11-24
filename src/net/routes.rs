//! How to reach a caller again, learned from its hello: at the address it
//! called from when that address is its own, or through the paired computer
//! that passed the call along.

use super::{Shared, stored_peer, update_peer};
use crate::model::{InstanceId, Peer};
use std::net::{IpAddr, SocketAddr};
use tracing::warn;

/// Where the caller can be called back: the address it called from, with the
/// port it listens on. Only when it says that address is its own: a call
/// passed along by another computer, or through a router that rewrites
/// addresses, arrives from an address that would reach someone else.
///
/// An address this computer, `mine`, holds too says only that a program on
/// this computer made the call. Every computer has loopback, and Docker
/// Desktop, Podman and virtual machines pass calls along from it for the
/// computers behind them; Podman's pasta even gives a container a copy of
/// the host's own address. Such a call counts only when the caller has the
/// same other addresses as this computer, and so is on it.
pub(super) fn callback(
    remote: SocketAddr,
    port: u16,
    own: &[IpAddr],
    mine: &[IpAddr],
) -> Option<SocketAddr> {
    let ip = remote.ip();
    let held_here = ip.is_loopback() || mine.contains(&ip);
    let from_caller = own.contains(&ip) && (!held_here || same_addresses(own, mine));
    (port != 0 && from_caller).then(|| SocketAddr::new(ip, port))
}

/// Whether two lists name the same addresses besides loopback. Sharing just
/// one proves nothing: Docker's 172.17.0.1, or a Mac's fe80::1, are on many.
fn same_addresses(a: &[IpAddr], b: &[IpAddr]) -> bool {
    let others = |list: &[IpAddr]| {
        let mut v: Vec<IpAddr> = list
            .iter()
            .copied()
            .filter(|ip| !ip.is_loopback())
            .collect();
        v.sort();
        v.dedup();
        v
    };
    others(a) == others(b)
}

/// The computer the caller says passed its call along, if this computer is
/// paired with it too. Only a hint at a way back: every way back is checked
/// again when it is used.
pub(super) async fn relay_of(
    shared: &Shared,
    caller: InstanceId,
    via: Option<InstanceId>,
) -> Option<InstanceId> {
    let via = via.filter(|r| *r != caller)?;
    let paired = shared.peers.read().await.iter().any(|p| p.id == via);
    paired.then_some(via)
}

/// A paired peer calling us shows where it is now; keeping that makes the
/// stored address follow it when its IP or port changes.
pub(super) async fn refresh_address(
    shared: &Shared,
    id: InstanceId,
    fingerprint: &str,
    addr: Option<SocketAddr>,
) {
    let Some(addr) = addr else { return };
    let stale = stored_peer(shared, id, fingerprint)
        .await
        .is_some_and(|p| p.last_address != Some(addr));
    if !stale {
        return;
    }
    let change = |p: &mut Peer| p.last_address = Some(addr);
    if let Err(e) = update_peer(shared, id, fingerprint, change).await {
        warn!("could not save the new address of {id}: {e:#}");
    }
}

/// Likewise for a paired peer calling through a relay: that is the way back.
/// A direct call says nothing about it, so it changes nothing.
pub(super) async fn refresh_via(
    shared: &Shared,
    id: InstanceId,
    fingerprint: &str,
    via: Option<InstanceId>,
) {
    let Some(via) = via else { return };
    let stale = stored_peer(shared, id, fingerprint)
        .await
        .is_some_and(|p| p.via != Some(via));
    if !stale {
        return;
    }
    if let Err(e) = update_peer(shared, id, fingerprint, |p| p.via = Some(via)).await {
        warn!("could not save which computer passes {id}'s calls along: {e:#}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ips(list: &[&str]) -> Vec<IpAddr> {
        list.iter().map(|ip| ip.parse().unwrap()).collect()
    }

    fn at(s: &str) -> SocketAddr {
        s.parse().unwrap()
    }

    #[test]
    fn a_call_from_the_callers_own_address_is_where_it_is_called_back() {
        let (own, mine) = (ips(&["127.0.0.1", "10.0.0.9"]), ips(&["10.0.0.5"]));
        let back = callback(at("10.0.0.9:50000"), 4242, &own, &mine);
        assert_eq!(back, Some(at("10.0.0.9:4242")));
        assert_eq!(callback(at("10.0.0.9:50000"), 0, &own, &mine), None);
        assert_eq!(callback(at("10.0.0.7:50000"), 4242, &own, &mine), None);
    }

    /// A container on a Mac calls through Docker Desktop, which connects
    /// from the Mac's loopback address; the container has one too.
    #[test]
    fn a_call_from_loopback_counts_only_from_this_computer() {
        let mine = ips(&["127.0.0.1", "::1", "fe80::1", "192.168.1.20"]);
        let container = ips(&["127.0.0.1", "::1", "172.17.0.2"]);
        assert_eq!(
            callback(at("127.0.0.1:50000"), 47820, &container, &mine),
            None
        );
        // Another copy on this computer, as DEVELOPMENT.md runs two.
        let back = callback(at("127.0.0.1:50000"), 47821, &mine, &mine);
        assert_eq!(back, Some(at("127.0.0.1:47821")));
        // Another Mac also has fe80::1, and maybe Docker's 172.17.0.1.
        let other_mac = ips(&["127.0.0.1", "::1", "fe80::1", "192.168.1.30"]);
        assert_eq!(
            callback(at("127.0.0.1:50000"), 47820, &other_mac, &mine),
            None
        );
        // A computer with no network has only loopback, and so has its caller.
        let alone = ips(&["127.0.0.1", "::1"]);
        assert!(callback(at("127.0.0.1:50000"), 47821, &alone, &alone).is_some());
    }

    /// Podman's pasta gives a container the host's address, beside a
    /// link-local one of its own.
    #[test]
    fn a_call_from_an_address_this_computer_holds_counts_only_from_it() {
        let mine = ips(&["127.0.0.1", "::1", "fe80::1", "192.168.1.20"]);
        let container = ips(&[
            "127.0.0.1",
            "::1",
            "fe80::9855:9aff:fe55:9a55",
            "192.168.1.20",
        ]);
        assert_eq!(
            callback(at("192.168.1.20:50000"), 47820, &container, &mine),
            None
        );
        // Another copy on this computer, calling it at its network address.
        let back = callback(at("192.168.1.20:50000"), 47821, &mine, &mine);
        assert_eq!(back, Some(at("192.168.1.20:47821")));
    }
}
