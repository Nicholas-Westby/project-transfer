//! Listening for connections: on IPv4, and on IPv6 too where it can.

use anyhow::Context;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use tokio::net::TcpListener;
use tracing::{info, warn};

/// Binds the saved port, else the preferred one, else any free port. True in
/// the second value when the saved port could not be used. For `::`, one
/// socket per family on the same port: a dual-stack one binds on macOS even
/// where another program has the IPv4 port, which then gets the calls.
pub(super) fn listen(
    ip: IpAddr,
    saved: u16,
    preferred: u16,
) -> anyhow::Result<(Vec<TcpListener>, bool)> {
    if ip != IpAddr::V6(Ipv6Addr::UNSPECIFIED) {
        let (l, moved) = listen_on(ip, saved, preferred)?;
        return Ok((vec![l], moved));
    }
    let (v4, moved) = listen_on(IpAddr::V4(Ipv4Addr::UNSPECIFIED), saved, preferred)?;
    let port = v4.local_addr()?.port();
    let mut all = vec![v4];
    // Without IPv6, as in many containers, IPv4 alone is enough.
    match bind(SocketAddr::new(ip, port)) {
        Ok(v6) => all.push(v6),
        Err(e) => info!("listening on IPv4 only, as IPv6 port {port} can't be used: {e}"),
    }
    Ok((all, moved))
}

fn listen_on(ip: IpAddr, saved: u16, preferred: u16) -> anyhow::Result<(TcpListener, bool)> {
    let first = if saved != 0 { saved } else { preferred };
    if first != 0 {
        match bind(SocketAddr::new(ip, first)) {
            Ok(l) => return Ok((l, false)),
            Err(e) => warn!("could not listen on port {first}: {e}"),
        }
    }
    let l = bind(SocketAddr::new(ip, 0)).context("could not listen for connections")?;
    Ok((l, saved != 0))
}

/// Reusing the address lets a restart take its port back while old
/// connections are still closing.
fn bind(addr: SocketAddr) -> std::io::Result<TcpListener> {
    use socket2::{Domain, Protocol, Socket, Type};
    let socket = Socket::new(Domain::for_address(addr), Type::STREAM, Some(Protocol::TCP))?;
    if addr.is_ipv6() {
        // IPv4 has a socket of its own, which finds a busy port.
        socket.set_only_v6(true)?;
    }
    // Windows lets SO_REUSEADDR bind a port another socket is listening on,
    // which would hide a busy port; its restarts do not need it anyway.
    #[cfg(not(windows))]
    socket.set_reuse_address(true)?;
    socket.set_nonblocking(true)?;
    socket.bind(&addr.into())?;
    socket.listen(128)?;
    TcpListener::from_std(socket.into())
}
