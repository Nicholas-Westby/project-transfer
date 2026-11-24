use super::*;

fn ips(list: &[&str]) -> Vec<IpAddr> {
    list.iter().map(|ip| ip.parse().unwrap()).collect()
}

fn at(s: &str) -> SocketAddr {
    s.parse().unwrap()
}

#[test]
fn the_names_are_the_ones_container_platforms_give_the_host() {
    assert_eq!(
        NAMES,
        [
            "host.docker.internal",
            "host.containers.internal",
            "host.lima.internal"
        ]
    );
}

#[test]
fn targets_are_the_resolved_names_and_the_gateway_on_the_usual_port() {
    // Podman's name for the host, Docker Desktop's twice, and the gateway.
    let resolved = ips(&["192.168.127.254", "192.168.65.254", "::ffff:192.168.65.254"]);
    let gateway = Some(Ipv4Addr::new(10, 0, 2, 2));
    let list = targets(&resolved, gateway, &ips(&["10.0.2.15", "127.0.0.1"]));
    assert_eq!(
        list,
        [
            at("10.0.2.2:47820"),
            at("192.168.65.254:47820"),
            at("192.168.127.254:47820")
        ]
    );
}

#[test]
fn targets_leave_out_this_computer_and_what_no_call_should_go_to() {
    let resolved = ips(&[
        // Docker Desktop names the host itself in the host's hosts file.
        "192.168.1.20",
        "127.0.0.1",
        "::1",
        "8.8.8.8",
        "0.0.0.0",
        "fe80::1",
        "fd00::7",
    ]);
    let own = ips(&["192.168.1.20", "127.0.0.1"]);
    let list = targets(&resolved, Some(Ipv4Addr::new(192, 168, 1, 1)), &own);
    assert_eq!(list, [at("192.168.1.1:47820"), at("[fd00::7]:47820")]);
    assert!(targets(&[], None, &own).is_empty());
}

fn answer(id: InstanceId, name: &str) -> Option<(InstanceId, String)> {
    Some((id, name.to_string()))
}

#[test]
fn a_host_is_found_when_it_first_answers_and_again_only_when_it_changes() {
    let mut w = Watch::default();
    let host = uuid::Uuid::new_v4();
    let (docker, gateway) = (at("192.168.65.254:47820"), at("172.17.0.1:47820"));
    assert!(w.round(&[(docker, None)]).is_empty());
    assert!(w.is_empty());
    let found = w.round(&[(docker, answer(host, "Studio")), (gateway, None)]);
    let seen = Discovered {
        id: host,
        name: "Studio".into(),
        addrs: vec![docker],
        version: PROTOCOL_VERSION,
        via: None,
    };
    assert_eq!(found, [DiscoveryEvent::Found(seen.clone())]);
    assert!(w.round(&[(docker, answer(host, "Studio"))]).is_empty());
    // Answering at a second address, then under a new name.
    let both = w.round(&[
        (docker, answer(host, "Studio")),
        (gateway, answer(host, "Studio")),
    ]);
    let mut there = seen.clone();
    there.addrs = vec![gateway, docker];
    assert_eq!(both, [DiscoveryEvent::Found(there.clone())]);
    let renamed = w.round(&[
        (docker, answer(host, "Desk")),
        (gateway, answer(host, "Desk")),
    ]);
    there.name = "Desk".into();
    assert_eq!(renamed, [DiscoveryEvent::Found(there)]);
    assert_eq!(w.hosts().count(), 1);
}

#[test]
fn a_host_is_lost_after_missing_three_rounds_in_a_row() {
    let mut w = Watch::default();
    let host = uuid::Uuid::new_v4();
    let docker = at("192.168.65.254:47820");
    assert_eq!(w.round(&[(docker, answer(host, "Studio"))]).len(), 1);
    // A miss or two in between is no news.
    assert!(w.round(&[(docker, None)]).is_empty());
    assert!(w.round(&[(docker, None)]).is_empty());
    assert!(w.round(&[(docker, answer(host, "Studio"))]).is_empty());
    assert!(w.round(&[(docker, None)]).is_empty());
    assert!(w.round(&[]).is_empty());
    assert_eq!(w.round(&[(docker, None)]), [DiscoveryEvent::Lost(host)]);
    assert!(w.is_empty());
    assert!(w.round(&[(docker, None)]).is_empty());
}

#[test]
fn another_computer_answering_at_an_address_takes_its_place() {
    let mut w = Watch::default();
    let (old, new) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
    let gateway = at("10.0.2.2:47820");
    w.round(&[(gateway, answer(old, "Old"))]);
    let events = w.round(&[(gateway, answer(new, "New"))]);
    assert_eq!(events.len(), 2, "{events:?}");
    assert_eq!(events[0], DiscoveryEvent::Lost(old));
    assert!(matches!(&events[1], DiscoveryEvent::Found(d) if d.id == new));
}
