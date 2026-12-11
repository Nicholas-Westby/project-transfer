//! Any device on the network can announce itself under any name.

use super::*;

fn announced(name: &str, other: InstanceId) -> String {
    let get = |k: &str| match k {
        "id" => Some(other.to_string()),
        "name" => Some(name.to_string()),
        "v" => Some("5".to_string()),
        _ => None,
    };
    let ip: IpAddr = "10.0.0.2".parse().unwrap();
    parse_txt(InstanceId::new_v4(), get, [ip], 4000)
        .unwrap()
        .name
}

#[test]
fn an_announced_name_comes_in_plain_or_says_it_is_unnamed() {
    let other = InstanceId::new_v4();
    assert_eq!(
        announced("Studio\u{202E} Mac\u{200B}\n", other),
        "Studio Mac"
    );
    let start = &other.simple().to_string()[..8];
    let unnamed = format!("Unnamed computer {start}");
    assert_eq!(announced("\u{2066}\u{FEFF}", other), unnamed);
}
