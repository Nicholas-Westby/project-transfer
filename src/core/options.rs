//! How a core starts: where it listens, and where it looks for others.

use super::ControlPort;
use crate::address::{CONTROL_PORT, DEFAULT_PORT};
use crate::update::Updates;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;

/// How the core listens; the defaults are what the app uses.
#[derive(Clone, Debug)]
pub struct StartOptions {
    /// Announce and browse with mDNS. Tests turn it off and add by address.
    pub discovery: bool,
    /// `::` listens on IPv6 and IPv4 both, or on IPv4 alone where this
    /// computer has no IPv6.
    pub bind_ip: IpAddr,
    /// Tried first when the saved port is 0; 0 here means any free port.
    pub preferred_port: u16,
    /// Folders inside it but outside the Projects folder land at the same
    /// place under the other computer's home (`transfer::home`).
    pub home: Option<PathBuf>,
    /// Where to look for the computer this one runs on, behind NAT.
    pub hosts: HostSearch,
    /// Whether and where this copy looks for a newer version of itself.
    /// Tests serve one locally or turn it off.
    pub updates: Updates,
    /// Where the control API answers other programs on this computer,
    /// while the settings have it on.
    pub control: ControlPort,
    /// This app's own program, which Environment runs. None for a copy
    /// that can't say: a test's own program would run its tests.
    pub program: Option<PathBuf>,
    /// How fast continuous pushes and pulls go about it.
    pub pace: super::ContinuousPace,
}

impl Default for StartOptions {
    fn default() -> StartOptions {
        StartOptions {
            discovery: true,
            bind_ip: IpAddr::V6(Ipv6Addr::UNSPECIFIED),
            preferred_port: DEFAULT_PORT,
            home: crate::transfer::home::real_home(),
            hosts: HostSearch::Usual,
            updates: Updates::for_this_copy(),
            control: ControlPort::At(CONTROL_PORT),
            program: None,
            pace: Default::default(),
        }
    }
}

/// Where to look for the computer this one runs on, when this one is in a
/// container or a virtual machine that mDNS can't see out of (`search`).
#[derive(Clone, Debug, PartialEq)]
pub enum HostSearch {
    Off,
    /// Where such a host usually is (`hosts::targets`).
    Usual,
    /// Only at these addresses, once every so often: for tests.
    At(Vec<SocketAddr>, Duration),
}
