//! Versions of the app that know none of the ways this one connects: until
//! protocol 5 they agree on keys without ML-KEM, and they show a certificate
//! where this one shows two bare keys. TLS fails before either computer says
//! who it is or what it runs. How it fails is all there is to go by, hence
//! "most likely".

use super::{NetEvent, Shared};
use rustls::{AlertDescription, PeerIncompatible};
use std::collections::HashSet;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use tracing::debug;

const WHY: &str = "most likely runs an older version of Project Transfer, which can't connect to \
                   this one. Update Project Transfer on that computer.";

/// The computer called most likely runs an older version. Whoever polls it
/// says so once.
#[derive(Debug)]
pub struct OlderVersion(String);

impl OlderVersion {
    /// `who` starts the sentence.
    pub(crate) fn of(who: &str) -> OlderVersion {
        OlderVersion(format!("{who} {WHY}"))
    }
}

impl std::fmt::Display for OlderVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for OlderVersion {}

/// Whether a call failed because the computer called knows no way to connect
/// with this one. It says only that the handshake failed, which between two
/// copies of the app means nothing else: a wrong signature has a word of its
/// own.
pub(super) fn answered(e: &std::io::Error) -> bool {
    matches!(
        tls_error(e),
        Some(rustls::Error::AlertReceived(
            AlertDescription::HandshakeFailure
        ))
    )
}

/// Whether a connection ended because its caller offered no way to agree on
/// keys that this computer takes, or would only show a certificate.
fn called(e: &anyhow::Error) -> bool {
    let io = e.chain().find_map(|c| c.downcast_ref::<std::io::Error>());
    matches!(
        io.and_then(tls_error),
        Some(rustls::Error::PeerIncompatible(
            PeerIncompatible::NoKxGroupsInCommon
                | PeerIncompatible::IncorrectCertificateTypeExtension
        ))
    )
}

fn tls_error(e: &std::io::Error) -> Option<&rustls::Error> {
    e.get_ref()?.downcast_ref()
}

/// The addresses older versions called from. A paired one asks for this
/// computer's status every few seconds, so its user hears of each once.
#[derive(Clone, Default)]
pub(super) struct OlderCallers(Arc<Mutex<HashSet<IpAddr>>>);

impl OlderCallers {
    /// Tells this computer's user, unless they know, when `e` ended a call
    /// from an older version. False when something else ended it.
    pub(super) async fn heard(&self, shared: &Shared, from: SocketAddr, e: &anyhow::Error) -> bool {
        if !called(e) {
            return false;
        }
        let ip = from.ip();
        let first = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(ip);
        debug!("turned away an older version of the app at {from}");
        if first {
            let _ = shared.events.send(NetEvent::Refused {
                peer_name: who(shared, ip).await,
                reason: format!("it {WHY}"),
            });
        }
        true
    }
}

/// What to call the computer at `ip`, which never said. A paired one last
/// reached or announced there most likely is the one.
async fn who(shared: &Shared, ip: IpAddr) -> String {
    let found = shared.found.read().await;
    let peers = shared.peers.read().await;
    let there = peers.iter().find(|p| {
        let seen = found.get(&p.id).into_iter().flatten();
        p.last_address.iter().chain(seen).any(|a| a.ip() == ip)
    });
    match there {
        Some(p) => format!("{} ({ip})", p.name),
        None => format!("a computer at {ip}"),
    }
}

#[cfg(test)]
#[path = "older_tests.rs"]
mod tests;
