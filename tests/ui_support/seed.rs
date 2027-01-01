//! Realistic states for the tests and screenshots: two peers, two
//! projects, a preview with every kind of change, a running command.

use project_transfer::core::{
    ActivityKind, ActivityLine, CommandRun, ControlState, OutputLine, PairPromptView, PeerView,
    PromptState, RunClock, RunStatus, UiState,
};
use project_transfer::manifest::{Change, Entry, Kind, Plan};
use project_transfer::model::{
    Command, Description, Direction, Folder, InstanceSettings, Os, Peer, Permissions, Project,
    ThemeChoice, TransferRecord,
};
use project_transfer::protocol::{RemoteFolder, RemoteProject};
use project_transfer::transfer::{FolderPreview, LeftOut, Preview, TransferRequest};
use std::path::PathBuf;
use std::time::Duration;
use uuid::Uuid;

const ALL: Permissions = Permissions {
    may_push_to_me: true,
    may_pull_from_me: true,
};

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

pub fn now_ms() -> i64 {
    project_transfer::transfer::projects::now_ms()
}

/// The system the tests aren't running on, which a command can come from.
pub fn elsewhere() -> Os {
    if cfg!(windows) {
        Os::MacOs
    } else {
        Os::Windows
    }
}

pub fn seeded_state() -> UiState {
    let me = InstanceSettings {
        id: id(1),
        name: "Studio Amber Otter".into(),
        projects_folder: PathBuf::from("/Users/jdoe/Dev"),
        conditional_ignores: Vec::new(),
        project_ignores: Default::default(),
        recovery: Default::default(),
        extra_ignores: vec!["*.log".into()],
        always_include: vec![".env.example".into()],
        removed_default_ignores: vec!["packages/".into()],
        last_peer: Some(id(2)),
        theme: ThemeChoice::Dark,
        port: 47820,
        last_started: None,
        project_sort: Default::default(),
        project_order: Vec::new(),
        project_groups: Default::default(),
        command_order: Default::default(),
        command_view: Default::default(),
        watch: Default::default(),
        list_width: Default::default(),
        text_size: Default::default(),
        control_api: Default::default(),
        control_transfers: Default::default(),
        remote_timeout: Default::default(),
        proposals: Default::default(),
        proposal_preferences: String::new(),
        sounds: Default::default(),
        away_sounds: Default::default(),
        notifications: Default::default(),
        block_scratchpad: false,
        hide_tours: false,
        unwrapped: false,
        input_types: Vec::new(),
    };
    let mut s = UiState::new(me, 47820);
    s.control = ControlState::On {
        url: "http://127.0.0.1:47821".into(),
        file: "/Users/jdoe/Library/Application Support/Project Transfer/control-api.json".into(),
    };
    let peer = |n, name: &str, online, seen| PeerView {
        peer: Peer {
            id: id(n),
            name: name.into(),
            fingerprint: "ab".repeat(48),
            allows: ALL,
            granted: ALL,
            last_address: None,
            via: None,
        },
        online,
        address: None,
        last_seen_ms: Some(now_ms() - seen),
    };
    s.peers = vec![
        peer(2, "Desktop Swift Heron", true, 2_000),
        peer(3, "Laptop Quiet Finch", false, 3 * 60_000),
    ];
    s.peers[1].peer.granted.may_push_to_me = false;
    s.selected_peer = Some(id(2));
    s.discovered = vec![project_transfer::discovery::Discovered {
        id: id(4),
        name: "Mini Brisk Lynx".into(),
        addrs: vec!["192.168.1.40:47820".parse().unwrap()],
        version: 1,
        via: None,
    }];

    let hooks = Command {
        id: id(30),
        label: "Install git hooks".into(),
        line: "git config core.hooksPath .githooks".into(),
        description: String::new(),
        input_types: Vec::new(),
        // Made on this computer, whatever system runs the tests: one made
        // on another asks to be looked over before it runs.
        created_on: Os::current(),
        updated_at_ms: 0,
        deleted: false,
        chain: None,
        confirm: false,
        minimum_s: None,
        last_run_hash: None,
        linked_to: None,
        remote: None,
    };
    let hooks = Command {
        last_run_hash: Some(project_transfer::commands::command_hash(&hooks)),
        ..hooks
    };
    let restore = Command {
        id: id(31),
        label: "Fetch dependencies".into(),
        line: "make deps".into(),
        description: "Installs the packages the app needs.".into(),
        input_types: Vec::new(),
        created_on: elsewhere(),
        updated_at_ms: 0,
        deleted: false,
        chain: None,
        confirm: false,
        minimum_s: None,
        last_run_hash: None,
        linked_to: None,
        remote: None,
    };
    let folder = |n, name: &str, path: &str| Folder {
        id: id(n),
        name: name.into(),
        local_path: Some(PathBuf::from(path)),
    };
    s.projects = vec![
        Project {
            id: id(10),
            name: "garden-planner".into(),
            folders: vec![
                folder(20, "app", "/Users/jdoe/Dev/garden-planner/app"),
                folder(
                    21,
                    "plant-data",
                    "/Users/jdoe/Dev/garden-planner/plant-data",
                ),
                Folder {
                    id: id(22),
                    name: "docs".into(),
                    local_path: None,
                },
            ],
            primary: id(20),
            commands: vec![hooks, restore],
            last_transfer: Some(TransferRecord {
                at_ms: now_ms() - 12 * 60_000,
                peer: id(2),
                direction: Direction::Push,
                files: 42,
                by_peer: false,
            }),
            description: Description {
                text: "Plans which vegetables go in which raised bed each season, and \
                       reminds us when to water, feed and harvest them.\nSeed list: \
                       https://example.com/garden-planner/seeds/2026/spring-and-summer-beds"
                    .into(),
                at_ms: 1,
            },
        },
        Project {
            id: id(11),
            name: "tide-tables".into(),
            folders: vec![folder(23, "tide-tables", "/Users/jdoe/Dev/tide-tables")],
            primary: id(23),
            commands: vec![],
            last_transfer: None,
            description: Default::default(),
        },
    ];
    s.remote_projects.insert(
        id(10),
        RemoteProject {
            name: "garden-planner".into(),
            folders: vec![
                RemoteFolder {
                    id: id(20),
                    name: "app".into(),
                    path: Some("D:\\dev\\garden-planner\\app".into()),
                    home_hint: None,
                    shown: None,
                },
                RemoteFolder {
                    id: id(22),
                    name: "docs".into(),
                    path: Some("D:\\dev\\garden-planner\\docs".into()),
                    home_hint: None,
                    shown: None,
                },
            ],
            primary: id(20),
            description: Default::default(),
            last_with_you: false,
        },
    );
    // Only on the peer, so the project list offers to pull it.
    s.remote_projects.insert(
        id(12),
        RemoteProject {
            name: "seed-catalog".into(),
            folders: vec![RemoteFolder {
                id: id(24),
                name: "seed-catalog".into(),
                path: Some("D:\\dev\\seed-catalog".into()),
                home_hint: None,
                shown: None,
            }],
            primary: id(24),
            description: Default::default(),
            last_with_you: false,
        },
    );
    let out = |t: &str, stderr| OutputLine::new(stderr, t);
    s.command_runs.insert(
        id(30),
        CommandRun {
            id: uuid::Uuid::new_v4(),
            lines: vec![
                out("Setting hooks path to .githooks", false),
                out("pre-commit: installed", false),
                out("warning: commit-msg hook is not executable", true),
            ],
            status: RunStatus::Running,
            input: None,
            asked_by: None,
            by_program: false,
            waiting: false,
            gated: false,
            sending: None,
            at: None,
            clock: RunClock::at(Duration::from_secs(12)),
            state: None,
        },
    );
    let line = |ago: i64, text: &str, kind| ActivityLine {
        at_ms: now_ms() - ago,
        text: text.into(),
        kind,
    };
    s.activity = vec![
        line(
            3_600_000,
            "Studio Amber Otter is listening on port 47820.",
            ActivityKind::Info,
        ),
        line(
            720_000,
            "Pushed 42 files to Desktop Swift Heron in 3.1 s.",
            ActivityKind::Info,
        ),
        line(
            180_000,
            "Laptop Quiet Finch went offline.",
            ActivityKind::Warn,
        ),
    ];
    s
}

pub fn file(rel: &str) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::File {
            size: 120,
            mtime_ms: 0,
            exec: false,
        },
    }
}

pub fn sample_preview(s: &UiState) -> Preview {
    let app = FolderPreview {
        folder: id(20),
        name: "app".into(),
        source_path: "/Users/jdoe/Dev/garden-planner/app".into(),
        dest_path: "D:\\dev\\garden-planner\\app".into(),
        dest_will_be_created: false,
        plan: Plan {
            changes: vec![
                Change::Add(file("src/new.rs")),
                Change::Add(file(".git/HEAD")),
                Change::Add(file(".git/objects/ab/cdef")),
                Change::Update {
                    entry: file("README.md"),
                    dest_newer: true,
                },
                Change::Update {
                    entry: file("plants.json"),
                    dest_newer: false,
                },
                Change::TimestampOnly(file("beds.toml")),
                Change::RemoveFile("todo.txt".into()),
                Change::RemoveDir {
                    rel: "old-sketches".into(),
                    files: 32,
                    ignored: 280,
                },
            ],
            needs_hash: vec![],
        },
        skipped: vec![(
            "aux.txt".into(),
            "`aux.txt` is a reserved name on Windows.".into(),
        )],
        left_in_place: vec![],
        replaced: vec![],
        leftovers: vec![],
        baseline: Default::default(),
        // As a preview leaves it: newer there, so unticked.
        newer: ["README.md".to_string()].into(),
        unticked: ["README.md".to_string()].into(),
        ..Default::default()
    };
    let data = FolderPreview {
        folder: id(21),
        name: "plant-data".into(),
        source_path: "/Users/jdoe/Dev/garden-planner/plant-data".into(),
        dest_path: "D:\\dev\\garden-planner\\plant-data".into(),
        dest_will_be_created: true,
        plan: Plan {
            changes: vec![Change::Add(file("tomato.csv"))],
            needs_hash: vec![],
        },
        skipped: vec![],
        left_in_place: vec![],
        replaced: vec![],
        leftovers: vec![],
        baseline: Default::default(),
        ..Default::default()
    };
    Preview {
        request: TransferRequest {
            peer: s.selected_peer.unwrap(),
            project: id(10),
            direction: Direction::Push,
            send_everything: false,
            only_chosen: false,
        },
        folders: vec![app, data],
        left_out: vec![LeftOut {
            name: "docs".into(),
            reason: "It is not on this computer, and pushing it would empty the copy on Desktop \
                     Swift Heron."
                .into(),
        }],
        warnings: vec![],
        link: None,
        description: false,
        description_left: false,
        sync: None,
        files_only: false,
        unseen: false,
        in_place: false,
    }
}

pub fn with_pair_prompt(s: &mut UiState) {
    s.pair_prompt = Some(PairPromptView {
        from_id: id(4),
        from_name: "Mini Brisk Lynx".into(),
        code: "481 205".into(),
        requested: ALL,
        offered: Permissions {
            may_push_to_me: false,
            may_pull_from_me: true,
        },
        state: PromptState::Asking,
        answer_by_ms: None,
    });
}
