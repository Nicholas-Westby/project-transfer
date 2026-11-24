//! The IPv4 default gateway, read from the system without running anything.
//! Under QEMU or VirtualBox NAT, and on a Linux Docker bridge, it is the
//! computer this one runs on.

use std::net::Ipv4Addr;

/// None when there is none, or it can't be read.
pub fn default_v4() -> Option<Ipv4Addr> {
    #[cfg(target_os = "linux")]
    {
        let table = std::fs::read_to_string("/proc/net/route").ok()?;
        from_proc_route(&table)
    }
    #[cfg(target_os = "macos")]
    {
        macos::default_v4()
    }
    #[cfg(windows)]
    {
        windows::default_v4()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        None
    }
}

/// The gateway of the default route with the lowest metric, from the text
/// of `/proc/net/route`, which shows addresses as hex in memory order.
#[cfg(any(test, target_os = "linux"))]
fn from_proc_route(table: &str) -> Option<Ipv4Addr> {
    const UP_THROUGH_GATEWAY: u32 = 0x1 | 0x2;
    let routes = table.lines().skip(1).filter_map(|line| {
        let f: Vec<&str> = line.split_whitespace().collect();
        let hex = |i: usize| u32::from_str_radix(f.get(i)?, 16).ok();
        let (dest, gateway, flags, mask) = (hex(1)?, hex(2)?, hex(3)?, hex(7)?);
        let metric: u32 = f.get(6)?.parse().ok()?;
        let default = dest == 0 && mask == 0 && gateway != 0;
        let usable = flags & UP_THROUGH_GATEWAY == UP_THROUGH_GATEWAY;
        (default && usable).then(|| (metric, Ipv4Addr::from(gateway.to_ne_bytes())))
    });
    routes.min_by_key(|(metric, _)| *metric).map(|(_, ip)| ip)
}

/// Where the fields this needs sit in a BSD route message.
#[cfg(any(test, target_os = "macos"))]
struct Layout {
    header: usize,
    flags: usize,
    addrs: usize,
}

/// The default route's gateway from a BSD routing table dump: messages of a
/// header and then the addresses its mask names, in bit order, each padded
/// to 4 bytes. One not tied to an interface wins over ones that are.
#[cfg(any(test, target_os = "macos"))]
fn from_route_dump(buf: &[u8], layout: &Layout) -> Option<Ipv4Addr> {
    const RTF_UP: i32 = 0x1;
    const RTF_GATEWAY: i32 = 0x2;
    const RTF_IFSCOPE: i32 = 0x100_0000;
    const RTA_DST: i32 = 0x1;
    const RTA_GATEWAY: i32 = 0x2;
    let int =
        |msg: &[u8], at: usize| Some(i32::from_ne_bytes(msg.get(at..at + 4)?.try_into().ok()?));
    let mut best: Option<(bool, Ipv4Addr)> = None;
    let mut rest = buf;
    while rest.len() >= layout.header {
        let len = usize::from(u16::from_ne_bytes([rest[0], rest[1]]));
        if len < layout.header || len > rest.len() {
            break;
        }
        let (msg, next) = rest.split_at(len);
        rest = next;
        let (Some(flags), Some(addrs)) = (int(msg, layout.flags), int(msg, layout.addrs)) else {
            continue;
        };
        let wanted = |have: i32, bits: i32| have & bits == bits;
        if !wanted(flags, RTF_UP | RTF_GATEWAY) || !wanted(addrs, RTA_DST | RTA_GATEWAY) {
            continue;
        }
        let dst = &msg[layout.header..];
        let gateway = dst.get(padded(dst)..).and_then(sockaddr_v4);
        if sockaddr_v4(dst) == Some(Ipv4Addr::UNSPECIFIED)
            && let Some(gateway) = gateway
        {
            let scoped = flags & RTF_IFSCOPE != 0;
            if best.is_none_or(|(was_scoped, _)| was_scoped && !scoped) {
                best = Some((scoped, gateway));
            }
        }
    }
    best.map(|(_, ip)| ip)
}

/// An IPv4 address from a `sockaddr_in`, which may come cut short: the
/// bytes left out are zero.
#[cfg(any(test, target_os = "macos"))]
fn sockaddr_v4(b: &[u8]) -> Option<Ipv4Addr> {
    const AF_INET: u8 = 2;
    let len = usize::from(*b.first()?).min(b.len());
    if len < 2 || b[1] != AF_INET {
        return None;
    }
    let mut ip = [0u8; 4];
    for (i, byte) in ip.iter_mut().enumerate() {
        if 4 + i < len {
            *byte = b[4 + i];
        }
    }
    Some(Ipv4Addr::from(ip))
}

/// How many bytes the address at the start of `b` takes up.
#[cfg(any(test, target_os = "macos"))]
fn padded(b: &[u8]) -> usize {
    match b.first().map_or(0, |l| usize::from(*l)) {
        0 => 4,
        len => 1 + ((len - 1) | 3),
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::net::Ipv4Addr;

    pub fn default_v4() -> Option<Ipv4Addr> {
        let mut mib = [
            libc::CTL_NET,
            libc::PF_ROUTE,
            0,
            libc::AF_INET,
            libc::NET_RT_FLAGS,
            libc::RTF_GATEWAY,
        ];
        let layout = super::Layout {
            header: size_of::<libc::rt_msghdr>(),
            flags: std::mem::offset_of!(libc::rt_msghdr, rtm_flags),
            addrs: std::mem::offset_of!(libc::rt_msghdr, rtm_addrs),
        };
        // The table can grow between asking its size and reading it.
        for _ in 0..3 {
            let mut len: libc::size_t = 0;
            // SAFETY: asks only for the size, with no buffer, per sysctl(3).
            let r = unsafe {
                let none = std::ptr::null_mut();
                libc::sysctl(mib.as_mut_ptr(), 6, none, &mut len, none, 0)
            };
            if r != 0 {
                return None;
            }
            len += len / 2 + 1;
            let mut buf = vec![0u8; len];
            // SAFETY: `buf` holds `len` bytes, and sysctl writes at most that.
            let r = unsafe {
                let none = std::ptr::null_mut();
                libc::sysctl(
                    mib.as_mut_ptr(),
                    6,
                    buf.as_mut_ptr().cast(),
                    &mut len,
                    none,
                    0,
                )
            };
            if r == 0 {
                buf.truncate(len);
                return super::from_route_dump(&buf, &layout);
            }
        }
        None
    }
}

/// The default route's next hop with the lowest metric, from rows of
/// (destination, mask, next hop, metric) with addresses in memory order.
#[cfg(any(test, windows))]
fn best_default(rows: impl Iterator<Item = (u32, u32, u32, u32)>) -> Option<Ipv4Addr> {
    rows.filter(|&(dest, mask, hop, _)| dest == 0 && mask == 0 && hop != 0)
        .min_by_key(|&(.., metric)| metric)
        .map(|(_, _, hop, _)| Ipv4Addr::from(hop.to_ne_bytes()))
}

#[cfg(windows)]
mod windows {
    use std::net::Ipv4Addr;
    use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, NO_ERROR};
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetIpForwardTable, MIB_IPFORWARDROW, MIB_IPFORWARDTABLE,
    };

    pub fn default_v4() -> Option<Ipv4Addr> {
        let mut size = 0u32;
        // The table can grow between asking its size and reading it.
        for _ in 0..3 {
            // u64s, so the rows inside are aligned.
            let mut buf = vec![0u64; (size as usize).div_ceil(8).max(1)];
            let table = buf.as_mut_ptr().cast::<MIB_IPFORWARDTABLE>();
            // SAFETY: `table` points at `size` bytes, which the call reads
            // at most; it says how many it needs when they aren't enough.
            let r = unsafe { GetIpForwardTable(table, &mut size, 0) };
            if r == ERROR_INSUFFICIENT_BUFFER {
                continue;
            }
            if r != NO_ERROR {
                return None;
            }
            // SAFETY: the call filled in the count and that many rows.
            let rows = unsafe {
                let n = (*table).dwNumEntries as usize;
                let first = std::ptr::addr_of!((*table).table).cast::<MIB_IPFORWARDROW>();
                std::slice::from_raw_parts(first, n)
            };
            let rows = rows.iter().map(|r| {
                (
                    r.dwForwardDest,
                    r.dwForwardMask,
                    r.dwForwardNextHop,
                    r.dwForwardMetric1,
                )
            });
            return super::best_default(rows);
        }
        None
    }
}

#[cfg(test)]
#[path = "gateway_tests.rs"]
mod tests;
