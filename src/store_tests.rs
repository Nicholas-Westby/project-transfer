use super::*;
use crate::model::*;
use uuid::Uuid;

#[test]
fn the_default_home_is_named_after_the_app_alone() {
    let root = default_root().unwrap();
    assert_eq!(root.file_name().unwrap(), "Project Transfer");
    #[cfg(target_os = "macos")]
    assert!(root.ends_with("Library/Application Support/Project Transfer"));
}

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let s = Store::open_at(dir.path().join("home")).unwrap();
    (dir, s)
}

fn sample_project() -> Project {
    let f = Folder {
        id: Uuid::new_v4(),
        name: "app".into(),
        local_path: Some("/x/app".into()),
    };
    Project {
        id: Uuid::new_v4(),
        name: "App".into(),
        primary: f.id,
        folders: vec![
            f,
            Folder {
                id: Uuid::new_v4(),
                name: "docs".into(),
                local_path: None,
            },
        ],
        commands: vec![Command {
            id: Uuid::new_v4(),
            label: "Build".into(),
            line: "cargo build".into(),
            description: String::new(),
            input_types: Vec::new(),
            created_on: Os::current(),
            updated_at_ms: 5,
            deleted: false,
            chain: None,
            minimum_s: None,
            last_run_hash: Some("abc".into()),
            linked_to: Some(Uuid::new_v4()),
            remote: None,
        }],
        last_transfer: Some(TransferRecord {
            at_ms: 9,
            peer: Uuid::new_v4(),
            direction: Direction::Pull,
            files: 3,
            by_peer: false,
        }),
        description: Description {
            text: "Plans the beds.\nWaters on Mondays.".into(),
            at_ms: 7,
        },
    }
}

#[test]
fn open_at_creates_dirs() {
    let (_d, s) = store();
    assert!(s.root().is_dir());
    assert!(s.identity_dir().is_dir());
    assert!(s.logs_dir().is_dir());
}

#[test]
fn instance_is_stable_across_loads() {
    let (_d, s) = store();
    let a = s.load_or_create_instance().unwrap();
    let b = s.load_or_create_instance().unwrap();
    assert_eq!(a, b);
    assert!(a.name.split(' ').count() >= 3);
    assert_eq!(a.theme, ThemeChoice::Dark);
    assert_eq!(a.port, 0);
}

#[test]
fn default_projects_folder_is_home_dev() {
    let (_d, s) = store();
    let a = s.load_or_create_instance().unwrap();
    let home = directories::UserDirs::new()
        .unwrap()
        .home_dir()
        .to_path_buf();
    assert_eq!(a.projects_folder, home.join("Dev"));
}

#[test]
fn instance_round_trips() {
    let (_d, s) = store();
    let mut a = s.load_or_create_instance().unwrap();
    a.name = "Renamed".into();
    a.theme = ThemeChoice::System;
    a.port = 4000;
    a.extra_ignores = vec!["*.tmp".into()];
    a.last_peer = Some(Uuid::new_v4());
    a.last_started = Some(LastStarted {
        kind: TransferKind::Sync,
        project: Uuid::new_v4(),
        peer: Uuid::new_v4(),
    });
    s.save_instance(&a).unwrap();
    assert_eq!(s.load_or_create_instance().unwrap(), a);
}

#[test]
fn an_instance_saved_before_the_dock_menu_remembers_no_transfer() {
    let (_d, s) = store();
    let old = r#"{"id":"7d8b6c1e-2f4a-4b5c-9d6e-0f1a2b3c4d5e","name":"Desk",
        "projects_folder":"/work/Dev"}"#;
    std::fs::write(s.root().join("instance.json"), old).unwrap();
    let loaded = s.load_or_create_instance().unwrap();
    assert_eq!(loaded.name, "Desk");
    assert_eq!(loaded.last_started, None);
}

#[test]
fn an_unknown_last_transfer_is_forgotten_not_fatal() {
    let (_d, s) = store();
    let newer = r#"{"id":"7d8b6c1e-2f4a-4b5c-9d6e-0f1a2b3c4d5e","name":"Desk",
        "projects_folder":"/work/Dev","port":4000,"last_started":{"kind":"Mirror",
        "project":"00000000-0000-0000-0000-00000000000a",
        "peer":"00000000-0000-0000-0000-000000000002"}}"#;
    std::fs::write(s.root().join("instance.json"), newer).unwrap();
    let loaded = s.load_or_create_instance().unwrap();
    assert_eq!((loaded.name.as_str(), loaded.port), ("Desk", 4000));
    assert_eq!(loaded.last_started, None);
}

#[test]
fn a_type_of_input_this_version_cannot_read_costs_only_itself() {
    let (_d, s) = store();
    // The second has a rule a newer version added; the third is damaged.
    let newer = r#"{"id":"7d8b6c1e-2f4a-4b5c-9d6e-0f1a2b3c4d5e","name":"Desk",
        "projects_folder":"/work/Dev","input_types":[
        {"id":"00000000-0000-0000-0000-00000000000a","name":"Env","pattern":"staging|production"},
        {"id":"00000000-0000-0000-0000-00000000000b","name":"Size","pattern":"[a-z]+","longest":3},
        {"id":7,"name":"Broken"},
        {"id":"00000000-0000-0000-0000-00000000000c","name":"Ticket","pattern":"[A-Z]+-[0-9]+"}]}"#;
    std::fs::write(s.root().join("instance.json"), newer).unwrap();
    let loaded = s.load_or_create_instance().unwrap();
    let names: Vec<&str> = loaded.input_types.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Env", "Ticket"]);
    // Not a list at all: none, and the app still starts.
    let odd = r#"{"id":"7d8b6c1e-2f4a-4b5c-9d6e-0f1a2b3c4d5e","name":"Desk",
        "projects_folder":"/work/Dev","input_types":"none"}"#;
    std::fs::write(s.root().join("instance.json"), odd).unwrap();
    assert!(s.load_or_create_instance().unwrap().input_types.is_empty());
}

#[test]
fn peers_round_trip_and_missing_is_empty() {
    let (_d, s) = store();
    assert!(s.load_peers().unwrap().is_empty());
    let p = Peer {
        id: Uuid::new_v4(),
        name: "Other".into(),
        fingerprint: "ff".into(),
        allows: Permissions {
            may_push_to_me: true,
            may_pull_from_me: false,
        },
        granted: Permissions {
            may_push_to_me: false,
            may_pull_from_me: true,
        },
        last_address: Some("192.168.1.5:4000".parse().unwrap()),
        via: None,
    };
    s.save_peers(std::slice::from_ref(&p)).unwrap();
    assert_eq!(s.load_peers().unwrap(), vec![p]);
}

#[test]
fn peers_saved_before_relays_existed_load_as_reached_directly() {
    let (_d, s) = store();
    let old = r#"[{"id":"7d8b6c1e-2f4a-4b5c-9d6e-0f1a2b3c4d5e","name":"Desk",
        "fingerprint":"ff","allows":{"may_push_to_me":true,"may_pull_from_me":false},
        "granted":{"may_push_to_me":false,"may_pull_from_me":true},
        "last_address":"192.168.1.5:4000"}]"#;
    std::fs::write(s.root().join("peers.json"), old).unwrap();
    let peers = s.load_peers().unwrap();
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0].via, None);
    assert_eq!(
        peers[0].last_address,
        Some("192.168.1.5:4000".parse().unwrap())
    );
}

/// Names kept from before peers' names were made plain on the way in.
#[test]
fn a_peers_name_kept_from_before_loads_plain() {
    let (_d, s) = store();
    let old = r#"[{"id":"7d8b6c1e-2f4a-4b5c-9d6e-0f1a2b3c4d5e","name":"De\u202esk\u200b",
        "fingerprint":"ff","allows":{"may_push_to_me":true,"may_pull_from_me":false},
        "granted":{"may_push_to_me":false,"may_pull_from_me":true},"last_address":null},
        {"id":"0a1b2c3d-2f4a-4b5c-9d6e-0f1a2b3c4d5e","name":"\u2066","fingerprint":"ee",
        "allows":{"may_push_to_me":false,"may_pull_from_me":false},
        "granted":{"may_push_to_me":false,"may_pull_from_me":false},"last_address":null}]"#;
    std::fs::write(s.root().join("peers.json"), old).unwrap();
    let names: Vec<String> = s
        .load_peers()
        .unwrap()
        .into_iter()
        .map(|p| p.name)
        .collect();
    assert_eq!(names, ["Desk", "Unnamed computer 0a1b2c3d"]);
}

#[test]
fn projects_round_trip_and_missing_is_empty() {
    let (_d, s) = store();
    assert!(s.load_projects().unwrap().is_empty());
    let p = sample_project();
    s.save_projects(std::slice::from_ref(&p)).unwrap();
    assert_eq!(s.load_projects().unwrap(), vec![p]);
}

#[test]
fn a_command_saved_before_shared_commands_loads_unlinked() {
    let (_d, s) = store();
    let old = r#"[{"id":"7d8b6c1e-2f4a-4b5c-9d6e-0f1a2b3c4d5e","name":"App",
        "folders":[],"primary":"7d8b6c1e-2f4a-4b5c-9d6e-0f1a2b3c4d5f",
        "commands":[{"id":"7d8b6c1e-2f4a-4b5c-9d6e-0f1a2b3c4d60","label":"Build",
        "line":"make","created_on":"MacOs","updated_at_ms":5,"deleted":false}],
        "last_transfer":null}]"#;
    std::fs::write(s.root().join("projects.json"), old).unwrap();
    let projects = s.load_projects().unwrap();
    assert_eq!(projects[0].commands[0].linked_to, None);
}

#[test]
fn shared_commands_round_trip_and_missing_is_empty() {
    let (_d, s) = store();
    assert!(s.load_shared_commands().unwrap().is_empty());
    let c = SharedCommand {
        local: None,
        id: Uuid::new_v4(),
        label: "Release".into(),
        line: "./release.sh".into(),
        description: String::new(),
        input_types: Vec::new(),
        created_on: Os::MacOs,
        updated_at_ms: 3,
        deleted: false,
    };
    s.save_shared_commands(std::slice::from_ref(&c)).unwrap();
    assert_eq!(s.load_shared_commands().unwrap(), vec![c]);
    assert!(s.root().join("shared-commands.json").is_file());
}

#[test]
fn corrupt_projects_error_names_file_and_keeps_it() {
    let (_d, s) = store();
    let path = s.root().join("projects.json");
    std::fs::write(&path, "{ not json").unwrap();
    let err = format!("{:#}", s.load_projects().unwrap_err());
    assert!(err.contains("projects.json"), "{err}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
}

#[test]
fn write_atomic_replaces_and_leaves_no_temp() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("f.json");
    write_atomic(&path, b"one").unwrap();
    write_atomic(&path, b"two").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"two");
    let names: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, vec![std::ffi::OsString::from("f.json")]);
}

#[test]
fn baselines_keep_every_bit_and_go_when_removed() {
    let (_d, s) = store();
    let project = Uuid::new_v4();
    assert_eq!(s.load_baselines(project).unwrap(), None);
    // Fingerprints use all 64 bits, which a JSON number must not round.
    let kept = Baselines {
        peer: Uuid::new_v4(),
        at_ms: 9,
        folders: [(Uuid::new_v4(), vec![1, u64::MAX])].into(),
    };
    s.save_baselines(project, &kept).unwrap();
    assert_eq!(s.load_baselines(project).unwrap(), Some(kept));
    s.remove_baselines(project).unwrap();
    assert_eq!(s.load_baselines(project).unwrap(), None);
    // Removing what isn't there is not an error.
    s.remove_baselines(project).unwrap();
}
