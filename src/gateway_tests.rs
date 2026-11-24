use super::*;

/// How `/proc/net/route` shows an address: its bytes in memory order, as hex.
fn hex(ip: [u8; 4]) -> String {
    format!("{:08X}", u32::from_ne_bytes(ip))
}

#[test]
fn the_default_route_with_the_lowest_metric_wins_in_proc_route() {
    let table = format!(
        "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
         wlan0\t00000000\t{wifi}\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
         eth0\t{net}\t00000000\t0001\t0\t0\t0\t{mask}\t0\t0\t0\n\
         eth0\t00000000\t{wired}\t0003\t0\t0\t100\t00000000\t0\t0\t0\n\
         tun0\t00000000\t{down}\t0002\t0\t0\t50\t00000000\t0\t0\t0\n",
        wifi = hex([192, 168, 1, 1]),
        net = hex([172, 17, 0, 0]),
        mask = hex([255, 255, 0, 0]),
        wired = hex([172, 17, 0, 1]),
        down = hex([10, 9, 9, 9]),
    );
    assert_eq!(from_proc_route(&table), Some(Ipv4Addr::new(172, 17, 0, 1)));
}

#[test]
fn no_default_route_means_no_gateway() {
    let table = format!(
        "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
         eth0\t{net}\t00000000\t0001\t0\t0\t0\t{mask}\t0\t0\t0\n",
        net = hex([10, 0, 2, 0]),
        mask = hex([255, 255, 255, 0]),
    );
    assert_eq!(from_proc_route(&table), None);
    assert_eq!(from_proc_route(""), None);
}

/// A macOS route message: the header, then destination and gateway.
fn message(flags: i32, dst: [u8; 4], gateway: [u8; 4]) -> Vec<u8> {
    const HEADER: usize = 92;
    let sockaddr = |ip: [u8; 4]| {
        let mut sa = vec![16u8, 2, 0, 0];
        sa.extend(ip);
        sa.extend([0u8; 8]);
        sa
    };
    let mut msg = vec![0u8; HEADER];
    msg[8..12].copy_from_slice(&flags.to_ne_bytes());
    msg[12..16].copy_from_slice(&(0x1 | 0x2 | 0x4i32).to_ne_bytes());
    msg.extend(sockaddr(dst));
    msg.extend(sockaddr(gateway));
    // The netmask, cut short as the kernel does for a default route.
    msg.extend([0u8, 0, 0, 0]);
    let len = msg.len() as u16;
    msg[0..2].copy_from_slice(&len.to_ne_bytes());
    msg
}

const MACOS: Layout = Layout {
    header: 92,
    flags: 8,
    addrs: 12,
};

#[test]
fn a_default_route_not_tied_to_an_interface_wins_in_a_route_dump() {
    let (up_gw, scoped) = (0x1 | 0x2, 0x1 | 0x2 | 0x100_0000);
    let mut dump = Vec::new();
    dump.extend(message(scoped, [0, 0, 0, 0], [10, 211, 55, 1]));
    dump.extend(message(up_gw, [192, 168, 64, 0], [192, 168, 64, 9]));
    dump.extend(message(up_gw, [0, 0, 0, 0], [192, 168, 64, 1]));
    assert_eq!(
        from_route_dump(&dump, &MACOS),
        Some(Ipv4Addr::new(192, 168, 64, 1))
    );
}

#[test]
fn a_route_dump_with_only_scoped_or_down_defaults_still_finds_one() {
    let scoped = 0x1 | 0x2 | 0x100_0000;
    let mut dump = message(0x2, [0, 0, 0, 0], [10, 0, 0, 1]);
    dump.extend(message(scoped, [0, 0, 0, 0], [10, 211, 55, 1]));
    assert_eq!(
        from_route_dump(&dump, &MACOS),
        Some(Ipv4Addr::new(10, 211, 55, 1))
    );
    assert_eq!(from_route_dump(&dump[..40], &MACOS), None);
    assert_eq!(from_route_dump(&[], &MACOS), None);
}

#[test]
fn the_cheapest_default_row_wins_on_windows() {
    let at = |ip: [u8; 4]| u32::from_ne_bytes(ip);
    let rows = [
        (0, 0, at([192, 168, 1, 1]), 50),
        (at([10, 0, 2, 0]), at([255, 255, 255, 0]), 0, 1),
        (0, 0, at([10, 0, 2, 2]), 25),
    ];
    let best = best_default(rows.into_iter());
    assert_eq!(best, Some(Ipv4Addr::new(10, 0, 2, 2)));
    assert_eq!(best_default(std::iter::empty()), None);
}

#[test]
fn reading_this_computers_gateway_does_not_fail() {
    // Whatever the network, the answer is an address or nothing.
    if let Some(ip) = default_v4() {
        assert!(!ip.is_unspecified(), "{ip}");
    }
}
