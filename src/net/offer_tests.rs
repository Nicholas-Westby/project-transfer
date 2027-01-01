//! What a computer ticked for a project's Pull files is answered when it
//! may neither push nor pull: the reads a pull of that project takes,
//! from the folders set up for it, and nothing else.

use crate::ignore_rules::IgnoreSpec;
use crate::model::{Folder, InstanceId, Peer, Permissions, Project};
use crate::net::server::{Side, session};
use crate::net::test_support::{addr, shared};
use crate::net::{NetEvent, Shared};
use crate::protocol::{PROTOCOL_VERSION, Request, Response, read_msg, write_msg};
use crate::remote_commands;
use crate::transfer::projects::update_projects;
use tokio::io::{AsyncReadExt, DuplexStream};
use tokio::sync::mpsc::UnboundedReceiver;
use uuid::Uuid;

const GARDEN: Uuid = Uuid::from_u128(10);
const APP: Uuid = Uuid::from_u128(20);
/// A folder of garden that Desk has no place for yet.
const DATA: Uuid = Uuid::from_u128(21);
const TIDES: Uuid = Uuid::from_u128(30);
const SRC: Uuid = Uuid::from_u128(40);

/// A session with Desk, which keeps garden and tides and lets the caller,
/// Sandbox, pull garden's files through the built-in command alone.
struct Desk {
    dir: tempfile::TempDir,
    s: Shared,
    to: DuplexStream,
    sandbox: InstanceId,
    /// What Desk's app hears of it.
    events: UnboundedReceiver<NetEvent>,
}

fn project(id: Uuid, name: &str, folders: Vec<Folder>) -> Project {
    Project {
        id,
        name: name.into(),
        primary: folders[0].id,
        folders,
        commands: vec![],
        last_transfer: None,
        description: Default::default(),
    }
}

async fn desk(allows: Permissions) -> Desk {
    let dir = tempfile::tempdir().unwrap();
    let (s, events) = shared(dir.path());
    let folder = |id, name: &str, set_up: bool| {
        let root = dir.path().join(name);
        if set_up {
            std::fs::create_dir_all(&root).unwrap();
            std::fs::write(root.join("notes.txt"), format!("{name} notes\n")).unwrap();
        }
        Folder {
            id,
            name: name.into(),
            local_path: set_up.then_some(root),
        }
    };
    let sandbox = Uuid::new_v4();
    let mut garden = project(
        GARDEN,
        "garden",
        vec![folder(APP, "app", true), folder(DATA, "data", false)],
    );
    garden
        .commands
        .push(remote_commands::pull_files(&[sandbox], 5));
    let tides = project(TIDES, "tides", vec![folder(SRC, "src", true)]);
    s.projects.write().await.extend([garden, tides]);
    s.peers.write().await.push(Peer {
        id: sandbox,
        name: "Sandbox".into(),
        fingerprint: "ff".into(),
        allows,
        granted: Permissions::default(),
        last_address: None,
        via: None,
    });
    let (mut to, mut from) = tokio::io::duplex(4 * 1024 * 1024);
    let host = s.clone();
    tokio::spawn(async move {
        let caller = addr("127.0.0.1:1");
        session(&host, Side::Direct, &mut from, "ff".into(), caller).await
    });
    let hello = Request::Hello {
        id: sandbox,
        name: "Sandbox".into(),
        version: PROTOCOL_VERSION,
        port: 0,
        addrs: vec![],
        via: None,
    };
    write_msg(&mut to, &hello).await.unwrap();
    let _: Response = read_msg(&mut to).await.unwrap();
    Desk {
        dir,
        s,
        to,
        sandbox,
        events,
    }
}

fn scan(project: Uuid, folder: Uuid, hint: Option<&str>) -> Request {
    Request::Manifest {
        project,
        folder,
        ignore: IgnoreSpec::default(),
        folder_name: "data".into(),
        project_name: "garden".into(),
        multi_folder: true,
        from_os: None,
        home_hint: hint.map(String::from),
        name_ignored_dirs: true,
        want_baseline: false,
        check: false,
        pass: None,
        quick: false,
        bound: false,
    }
}

fn file(project: Uuid, folder: Uuid) -> Request {
    Request::GetFile {
        project,
        folder,
        rel: "notes.txt".into(),
    }
}

impl Desk {
    async fn ask(&mut self, req: Request) -> Response {
        write_msg(&mut self.to, &req).await.unwrap();
        read_msg(&mut self.to).await.unwrap()
    }

    async fn refused(&mut self, req: Request) -> String {
        match self.ask(req.clone()).await {
            Response::Refused { reason } => reason,
            other => panic!("{req:?} was answered with {other:?}"),
        }
    }

    async fn bytes(&mut self, len: u64) -> Vec<u8> {
        let mut buf = vec![0; len as usize];
        self.to.read_exact(&mut buf).await.unwrap();
        buf
    }
}

#[tokio::test]
async fn a_ticked_computer_reads_what_a_pull_of_that_project_takes() {
    let mut d = desk(Permissions::default()).await;
    let Response::ProjectInfo(Some(info)) = d.ask(Request::ProjectInfo { project: GARDEN }).await
    else {
        panic!("expected the project");
    };
    assert_eq!(info.name, "garden");
    let Response::Manifest(listed) = d.ask(scan(GARDEN, APP, None)).await else {
        panic!("expected the folder's files");
    };
    assert!(listed.set_up && listed.exists);
    assert_eq!(listed.manifest.entries[0].rel, "notes.txt");
    let hashes = Request::Hashes {
        project: GARDEN,
        folder: APP,
        paths: vec!["notes.txt".into()],
    };
    let Response::Hashes(found) = d.ask(hashes).await else {
        panic!("expected the hashes");
    };
    assert_eq!(found.len(), 1);
    let Response::FileHeader { size, .. } = d.ask(file(GARDEN, APP)).await else {
        panic!("expected the file");
    };
    assert_eq!(d.bytes(size).await, b"app notes\n");
    let peek = Request::ReadFile {
        project: GARDEN,
        folder: APP,
        rel: "notes.txt".into(),
        max: 3,
        from: 0,
    };
    let Response::FilePart { len, .. } = d.ask(peek).await else {
        panic!("expected the start of the file");
    };
    assert_eq!(d.bytes(len).await, b"app");
    let still = Request::ReadStill {
        project: GARDEN,
        folder: APP,
        rel: "notes.txt".into(),
    };
    let none = d.ask(still).await;
    assert!(matches!(none, Response::Still { len: 0, .. }), "{none:?}");
    let done = Request::EndPull {
        project: GARDEN,
        removed: None,
        failed: None,
        files: 1,
        pass: None,
    };
    assert_eq!(d.ask(done).await, Response::Ok);
    let all = d.s.projects.read().await;
    let last = all[0].last_transfer.as_ref().unwrap();
    assert_eq!((last.peer, last.by_peer, last.files), (d.sandbox, true, 1));
}

#[tokio::test]
async fn no_other_project_is_read_through_it() {
    let mut d = desk(Permissions::default()).await;
    for req in [
        Request::ProjectInfo { project: TIDES },
        scan(TIDES, SRC, None),
        file(TIDES, SRC),
        Request::ReadFile {
            project: TIDES,
            folder: SRC,
            rel: "notes.txt".into(),
            max: 3,
            from: 0,
        },
        Request::ReadStill {
            project: TIDES,
            folder: SRC,
            rel: "notes.txt".into(),
        },
        Request::EndPull {
            project: TIDES,
            removed: None,
            failed: None,
            files: 1,
            pass: None,
        },
    ] {
        let why = d.refused(req).await;
        assert!(why.contains("Desk doesn't let this computer"), "{why}");
    }
}

#[tokio::test]
async fn nothing_is_written_or_changed_through_it() {
    let mut d = desk(Permissions::default()).await;
    let before = d.s.projects.read().await.clone();
    let garden = before[0].clone();
    for req in [
        Request::ExchangeCommands {
            project: GARDEN,
            commands: vec![],
            shared: Some(vec![]),
        },
        Request::CountFiles {
            project: GARDEN,
            folder: APP,
            dirs: vec![],
        },
        Request::SyncProject {
            project: crate::transfer::projects::wire_project(&garden),
            home_hints: Default::default(),
        },
        Request::SetFolderPath {
            project: GARDEN,
            folder: APP,
            path: "~/elsewhere".into(),
        },
        Request::BeginPush {
            project: crate::transfer::projects::wire_project(&garden),
            folder: APP,
            expected_path: String::new(),
            home_hints: Default::default(),
            only: false,
            pass: None,
            bound: false,
            own_times: false,
        },
    ] {
        d.refused(req).await;
    }
    assert_eq!(*d.s.projects.read().await, before);
}

#[tokio::test]
async fn a_folder_not_set_up_is_said_to_be_missing_and_nothing_is_looked_at_for_it() {
    let mut d = desk(Permissions::default()).await;
    // A place of the caller's choosing, which holds files.
    let home = d.dir.path().join("home");
    std::fs::create_dir_all(home.join("secrets")).unwrap();
    std::fs::write(home.join("secrets/key.txt"), "s3cret").unwrap();
    let Response::Manifest(listed) = d.ask(scan(GARDEN, DATA, Some("secrets"))).await else {
        panic!("expected an answer about the folder");
    };
    assert!(!listed.set_up && !listed.exists);
    assert!(listed.manifest.entries.is_empty());
    assert_eq!(listed.path, "");
    // Nor a folder the project doesn't have.
    let unknown = Uuid::from_u128(99);
    let Response::Manifest(listed) = d.ask(scan(GARDEN, unknown, Some("secrets"))).await else {
        panic!("expected an answer about the folder");
    };
    assert!(!listed.set_up && listed.manifest.entries.is_empty());
    let hashes = Request::Hashes {
        project: GARDEN,
        folder: DATA,
        paths: vec!["key.txt".into()],
    };
    assert_eq!(d.ask(hashes).await, Response::Hashes(Default::default()));
    d.refused(file(GARDEN, DATA)).await;
}

#[tokio::test]
async fn unticking_the_computer_ends_what_it_reads_at_once() {
    let mut d = desk(Permissions::default()).await;
    assert!(matches!(
        d.ask(file(GARDEN, APP)).await,
        Response::FileHeader { .. }
    ));
    d.bytes(10).await;
    update_projects(&d.s, |all| {
        remote_commands::allow(&mut all[0].commands[0], &[], 9);
        Ok(())
    })
    .await
    .unwrap();
    let why = d.refused(file(GARDEN, APP)).await;
    assert!(why.contains("doesn't let this computer pull"), "{why}");
}

#[tokio::test]
async fn a_computer_that_may_pull_anyway_is_answered_as_before() {
    let allows = Permissions {
        may_push_to_me: false,
        may_pull_from_me: true,
    };
    let mut d = desk(allows).await;
    // Its permission reaches every project, and a folder not set up is
    // looked for where it would land.
    let Response::Manifest(listed) = d.ask(scan(GARDEN, DATA, None)).await else {
        panic!("expected the folder's place");
    };
    assert!(!listed.set_up && !listed.path.is_empty());
    assert!(matches!(
        d.ask(file(TIDES, SRC)).await,
        Response::FileHeader { .. }
    ));
}

#[path = "offer_push_tests.rs"]
mod push;

#[path = "offer_groups_tests.rs"]
mod groups;

#[path = "offer_times_tests.rs"]
mod times;

#[tokio::test]
async fn the_file_protocol_cannot_skip_a_gated_pull() {
    let mut d = desk(Permissions::default()).await;
    update_projects(&d.s, |all| {
        all[0].commands[0].remote.as_mut().unwrap().gated = true;
        Ok(())
    })
    .await
    .unwrap();
    d.refused(file(GARDEN, APP)).await;
    d.refused(scan(GARDEN, APP, None)).await;
}
