//! Whole transfers to a disk with FAT, for which a folder of that name stands
//! (`mtime::FAT`).

use crate::manifest::{Change, Entry, Kind, Plan, mtime_ms};
use crate::model::{Direction, Folder, Os, Peer, Permissions, Project, ProjectId};
use crate::net::test_support::shared;
use crate::net::{Connection, Shared, serve};
use crate::protocol::{Request, Response};
use crate::transfer::baseline::{Baseline, by_own_time, fingerprint, settled};
use crate::transfer::changed::Edit;
use crate::transfer::check::{Known, check_listed};
use crate::transfer::listed::{Listed, Listing};
use crate::transfer::mtime::{self, FAT};
use crate::transfer::projects::wire_project;
use crate::transfer::status::{direction, summarize};
use crate::transfer::{FolderPreview, Preview, TransferRequest, execute, prepare};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const SAVED: i64 = 1_700_000_001_237;
pub const GARDEN: ProjectId = Uuid::from_u128(1);
const FILES: [&str; 3] = ["old.md", "plan.md", "z.md"];

/// Two paired computers, one of which has a project that went to the other
/// one's disk with FAT.
pub struct Two {
    pub a: Shared,
    pub b: Peer,
    theirs: Shared,
    pub way: Direction,
    pub from: PathBuf,
    pub to: PathBuf,
    _dir: tempfile::TempDir,
}

async fn known(s: &Shared, at: Option<std::net::SocketAddr>) -> Peer {
    let all = Permissions {
        may_push_to_me: true,
        may_pull_from_me: true,
    };
    let me = s.settings.read().await;
    Peer {
        id: me.id,
        name: me.name.clone(),
        fingerprint: s.identity.fingerprint(),
        allows: all,
        granted: all,
        last_address: at,
        via: None,
    }
}

pub async fn two(way: Direction) -> Two {
    let dir = tempfile::tempdir().unwrap();
    let [(a, _), (b, _)] = ["a", "b"].map(|name| shared(&dir.path().join(name)));
    let (from, to) = match way {
        Direction::Push => (&a, &b),
        Direction::Pull => (&b, &a),
    };
    let (src, disk) = (dir.path().join("src/garden"), dir.path().join(FAT));
    for name in FILES {
        save(&src.join(name), "one", SAVED);
    }
    let folder = Folder {
        id: Uuid::from_u128(2),
        name: "garden".into(),
        local_path: Some(src.clone()),
    };
    from.projects.write().await.push(Project {
        id: GARDEN,
        name: "Garden".into(),
        primary: folder.id,
        folders: vec![folder],
        commands: vec![],
        last_transfer: None,
        description: Default::default(),
    });
    to.settings.write().await.projects_folder = disk.clone();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let there = known(&b, Some(listener.local_addr().unwrap())).await;
    a.peers.write().await.push(there.clone());
    b.peers.write().await.push(known(&a, None).await);
    tokio::spawn(serve(b.clone(), listener));
    let t = Two {
        a,
        b: there,
        theirs: b,
        way,
        from: src,
        to: disk.join("garden"),
        _dir: dir,
    };
    t.goes().await;
    t
}

pub fn save(path: &Path, text: &str, at: i64) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    mtime::set(path, at).unwrap();
}

fn time(path: &Path) -> i64 {
    mtime_ms(&path.metadata().unwrap())
}

impl Two {
    pub async fn conn(&self) -> Connection {
        let at = self.b.last_address.unwrap();
        let conn = Connection::open_peer(at, &self.a, &self.b).await;
        conn.unwrap()
    }

    async fn goes(&self) -> Preview {
        let mut conn = self.conn().await;
        let req = TransferRequest {
            peer: self.b.id,
            project: GARDEN,
            direction: self.way,
            send_everything: false,
            only_chosen: false,
        };
        let preview = prepare(&mut conn, &self.a, req).await.unwrap();
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let went = execute(&mut conn, &self.a, preview.clone(), tx, Default::default()).await;
        assert_eq!(went.unwrap().failures, []);
        preview
    }

    /// Which way Transfer status says that a sync would go.
    pub async fn status(&self) -> Option<Direction> {
        let me = self.a.settings.read().await.id;
        let of = async |s: &Shared, peer| {
            let p = s.projects.read().await[0].clone();
            let found = summarize(s, &p, peer, Os::current(), false).await;
            found.unwrap().0
        };
        let mine = of(&self.a, self.b.id).await;
        direction(Some(&mine), &of(&self.theirs, me).await)
    }

    /// What a check lists: of the computer that files come from, of the
    /// other one and of both.
    pub async fn lists(&self) -> [Vec<(Edit, String)>; 3] {
        let mut conn = self.conn().await;
        let Ok(Response::Status { projects, .. }) = conn.request(&Request::Status).await else {
            panic!("no status")
        };
        let mut known = Known::default();
        let found = check_listed(&mut conn, &self.a, GARDEN, &projects, &mut known).await;
        let Listing {
            here, there, both, ..
        } = found.unwrap().1;
        let named = |l: Listed| (l.edit, l.rel);
        let both = both.into_iter().map(|(l, _)| named(l)).collect();
        let [here, there] = [here, there].map(|l| l.into_iter().map(named).collect());
        match self.way {
            Direction::Push => [here, there, both],
            Direction::Pull => [there, here, both],
        }
    }
}

/// The disk has each of them by a time of its own, and both hold it all the
/// same. So whatever becomes of one is known to be of one computer alone.
#[tokio::test]
async fn what_went_to_such_a_disk_changes_on_one_computer_alone() {
    for way in [Direction::Push, Direction::Pull] {
        let t = two(way).await;
        assert_eq!(time(&t.to.join("plan.md")), SAVED - 1237);
        assert_eq!(t.lists().await, [vec![], vec![], vec![]], "{way:?}");
        save(&t.from.join("plan.md"), "two!", SAVED + 60_000);
        fs::remove_file(t.from.join("old.md")).unwrap();
        let ours = vec![
            (Edit::Removed, "old.md".to_owned()),
            (Edit::Changed, "plan.md".into()),
        ];
        assert_eq!(t.lists().await, [ours, vec![], vec![]], "{way:?}");
        // Nothing there is taken for work that only that computer has.
        let f = &t.goes().await.folders[0];
        assert_eq!(f.unproven.iter().count(), 0, "{way:?}: {:?}", f.unproven);
        assert_eq!(fs::read_to_string(t.to.join("plan.md")).unwrap(), "two!");
        assert!(!t.to.join("old.md").exists());
        // Nor after that is what the other one changes.
        save(&t.to.join("plan.md"), "theirs", SAVED + 90_000);
        let theirs = vec![(Edit::Changed, "plan.md".to_owned())];
        assert_eq!(t.lists().await, [vec![], theirs, vec![]], "{way:?}");
    }
}

/// Set right, a time is another one there too.
#[tokio::test]
async fn so_does_one_whose_time_was_set() {
    for way in [Direction::Push, Direction::Pull] {
        let t = two(way).await;
        mtime::set(&t.to.join("plan.md"), SAVED - 60_000).unwrap();
        assert_eq!(t.goes().await.folders[0].plan.changes.len(), 1);
        assert_eq!(time(&t.to.join("plan.md")), SAVED - 1237);
        save(&t.from.join("plan.md"), "two!", SAVED + 60_000);
        let ours = vec![(Edit::Changed, "plan.md".to_owned())];
        assert_eq!(t.lists().await, [ours, vec![], vec![]], "{way:?}");
    }
}

/// By two times it is one file still. Counted twice, the half of them would
/// look gone here, and outvote what changed there.
#[tokio::test]
async fn transfer_status_counts_each_of_them_once() {
    let t = two(Direction::Push).await;
    for again in [false, true] {
        if again {
            t.goes().await;
        }
        save(&t.to.join("plan.md"), "theirs", SAVED + 60_000);
        let way = t.status().await;
        assert_eq!(way, Some(Direction::Pull), "after two pushes: {again}");
        save(&t.to.join("plan.md"), "one", SAVED);
    }
}

/// So does the one that a push left alone, as it was made a program there.
#[cfg(unix)]
#[tokio::test]
async fn one_that_is_left_alone_counts_once_too() {
    use std::os::unix::fs::PermissionsExt;
    let t = two(Direction::Push).await;
    let runs = fs::Permissions::from_mode(0o755);
    fs::set_permissions(t.to.join("plan.md"), runs).unwrap();
    for _ in 0..2 {
        let f = &t.goes().await.folders[0];
        assert!(f.is_unticked("plan.md"), "{:?}", f.plan);
        assert_eq!(t.status().await, Some(Direction::Pull));
    }
}

/// An older version doesn't know the answer that tells the time, and would
/// stop there.
#[tokio::test]
async fn only_a_push_that_asks_for_it_hears_of_the_time() {
    let t = two(Direction::Push).await;
    let project = t.a.projects.read().await[0].clone();
    for own_times in [false, true] {
        let mut conn = t.conn().await;
        let begin = Request::BeginPush {
            project: wire_project(&project),
            folder: project.primary,
            expected_path: t.to.display().to_string(),
            home_hints: Default::default(),
            only: false,
            pass: None,
            bound: false,
            own_times,
        };
        assert_eq!(conn.request(&begin).await.unwrap(), Response::Ok);
        let put = Request::PutFile {
            rel: "plan.md".into(),
            size: 3,
            mtime_ms: SAVED,
            exec: false,
        };
        conn.send(&put).await.unwrap();
        conn.send_raw(b"new").await.unwrap();
        let time = Request::SetMtime {
            rel: "old.md".into(),
            mtime_ms: SAVED + 10_000,
        };
        conn.send(&time).await.unwrap();
        for at in [SAVED, SAVED + 10_000] {
            let own = Response::OwnTime {
                size: 3,
                mtime_ms: at - 1237,
            };
            let want = if own_times { own } else { Response::Ok };
            assert_eq!(conn.recv().await.unwrap(), want);
        }
    }
}

/// What didn't arrive after all isn't there by any time, and what only "Send
/// everything" moves is never on record.
#[test]
fn only_what_arrived_and_counts_goes_on_record_by_its_own_time() {
    let file = |rel: &str| Entry {
        rel: rel.into(),
        kind: Kind::File {
            size: 3,
            mtime_ms: SAVED,
            exec: false,
        },
    };
    let all = ["came.md", "failed.md", "ignored.md"];
    let on_record = all[..2].iter().map(|rel| fingerprint(rel, 3, SAVED));
    let f = FolderPreview {
        plan: Plan {
            changes: all.iter().map(|rel| Change::Add(file(rel))).collect(),
            ..Default::default()
        },
        baseline: on_record.collect(),
        ..Default::default()
    };
    let print = |rel: &str| fingerprint(rel, 3, SAVED - 1237);
    let own = all.map(|rel| (rel.to_owned(), print(rel))).into();
    let failed = ["failed.md"].into();
    let mut held = settled(&f, &failed);
    by_own_time(&mut held, &f, &failed, &own);
    let held: Baseline = held.into_iter().collect();
    assert!(held.holds("came.md", 3, SAVED) && held.holds("came.md", 3, SAVED - 1237));
    assert!(!held.holds("failed.md", 3, SAVED - 1237));
    assert!(!held.holds("ignored.md", 3, SAVED - 1237));
    assert_eq!(held.files(), 1);
}
