use super::*;
use crate::core::PeerView;
use crate::model::{Folder, Peer, Permissions, Project};
use crate::protocol::RemoteProject;
use std::path::PathBuf;

fn id(n: u128) -> ProjectId {
    uuid::Uuid::from_u128(n)
}

fn project(n: u128, name: &str, here: bool) -> Project {
    Project {
        id: id(n),
        name: name.into(),
        folders: vec![Folder {
            id: id(100 + n),
            name: name.into(),
            local_path: here.then(|| PathBuf::from(format!("/dev/{name}"))),
        }],
        primary: id(100 + n),
        commands: vec![],
        last_transfer: None,
        description: Default::default(),
    }
}

fn remote(name: &str) -> RemoteProject {
    RemoteProject {
        name: name.into(),
        folders: vec![],
        primary: id(0),
        description: Default::default(),
        last_with_you: false,
    }
}

/// Here: web (on the other computer too), api, and docs with no folder
/// here yet. Only on the other computer: seeds.
fn state() -> UiState {
    let me = serde_json::from_value(serde_json::json!({
        "id": uuid::Uuid::nil(),
        "name": "Desk",
        "projects_folder": "/dev",
    }))
    .unwrap();
    let mut s = UiState::new(me, 0);
    s.projects = vec![
        project(1, "web", true),
        project(2, "api", true),
        project(3, "docs", false),
    ];
    s.remote_projects.insert(id(1), remote("web"));
    s.remote_projects.insert(id(9), remote("seeds"));
    s.peers = vec![PeerView {
        peer: Peer {
            id: id(50),
            name: "Desktop Swift Heron".into(),
            fingerprint: String::new(),
            allows: Permissions::default(),
            granted: Permissions::default(),
            last_address: None,
            via: None,
        },
        online: true,
        address: None,
        last_seen_ms: None,
    }];
    s.selected_peer = Some(id(50));
    s
}

#[test]
fn the_list_ends_with_projects_only_on_the_other_computer_while_it_answers() {
    let mut s = state();
    let here = |s: &UiState| -> Vec<ProjectId> {
        let mine: Vec<&Project> = s.projects.iter().collect();
        listed(s, &mine)
    };
    assert_eq!(here(&s), vec![id(1), id(2), id(3), id(9)]);
    s.peers[0].online = false;
    assert_eq!(here(&s), vec![id(1), id(2), id(3)]);
}

#[test]
fn a_click_toggles_and_the_order_is_the_lists() {
    let mut sel = Selection::default();
    sel.toggle(id(9));
    sel.toggle(id(2));
    sel.toggle(id(1));
    sel.toggle(id(2));
    let listed = [id(1), id(2), id(3), id(9)];
    assert_eq!(sel.in_order(&listed), vec![id(1), id(9)]);
    // One no longer listed stays ticked but out of the way.
    assert_eq!(sel.in_order(&listed[..3]), vec![id(1)]);
}

#[test]
fn a_shift_click_ticks_the_range_from_the_last_click_either_way() {
    let listed = [id(1), id(2), id(3), id(9)];
    let mut sel = Selection::default();
    sel.toggle(id(3));
    sel.extend(&listed, id(1));
    assert_eq!(sel.in_order(&listed), vec![id(1), id(2), id(3)]);
    sel.extend(&listed, id(9));
    assert_eq!(sel.in_order(&listed), listed.to_vec());
    // Nothing clicked yet: just the one.
    let mut fresh = Selection::default();
    fresh.extend(&listed, id(2));
    assert_eq!(fresh.in_order(&listed), vec![id(2)]);
}

#[test]
fn each_button_takes_the_projects_it_can_move() {
    let s = state();
    let all = [id(1), id(2), id(3), id(9)];
    let take = |k| for_kind(&s, &all, k).0;
    assert_eq!(take(TransferKind::Push), vec![id(1), id(2)]);
    assert_eq!(take(TransferKind::Pull), vec![id(1), id(9)]);
    assert_eq!(take(TransferKind::Sync), all.to_vec());
}

#[test]
fn the_words_under_a_button_name_what_it_leaves_out() {
    let s = state();
    let all = [id(1), id(2), id(3), id(9)];
    let (blocked, note) = kind_words(&s, &all, TransferKind::Push, "Desktop Swift Heron");
    assert_eq!(blocked, None);
    assert_eq!(
        note.as_deref(),
        Some("Leaves out docs and seeds, with no folder on this computer.")
    );
    let (_, note) = kind_words(&s, &all, TransferKind::Pull, "Desktop Swift Heron");
    assert_eq!(
        note.as_deref(),
        Some("Leaves out api and docs, which aren't on Desktop Swift Heron.")
    );
    assert_eq!(
        kind_words(&s, &all, TransferKind::Sync, "Desktop Swift Heron"),
        (None, None)
    );
    let (blocked, _) = kind_words(
        &s,
        &[id(2), id(3)],
        TransferKind::Pull,
        "Desktop Swift Heron",
    );
    assert_eq!(
        blocked.as_deref(),
        Some("None of these projects are on Desktop Swift Heron.")
    );
    let (blocked, _) = kind_words(&s, &[], TransferKind::Sync, "Desktop Swift Heron");
    assert!(blocked.is_some());
}
