use super::*;
use crate::model::{Direction, Project, TransferRecord};
use uuid::Uuid;

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let s = Store::open_at(dir.path().to_path_buf()).unwrap();
    (dir, s)
}

fn kept(peer: InstanceId, print: u64) -> Baselines {
    Baselines {
        at_ms: 9,
        folders: [(Uuid::new_v4(), vec![1, print])].into(),
        ..Baselines::none(peer)
    }
}

#[test]
fn a_record_keeps_every_bit_and_goes_when_removed() {
    let (_d, s) = store();
    let (project, peer) = (Uuid::new_v4(), Uuid::new_v4());
    assert_eq!(s.load_baselines(project, peer).unwrap(), None);
    // Fingerprints use all 64 bits, which a JSON number must not round.
    let mut b = kept(peer, u64::MAX);
    let folder = *b.folders.keys().next().unwrap();
    b.places.insert(folder, ["C:\\web".into(), "/web".into()]);
    s.save_baselines(project, &b).unwrap();
    assert_eq!(s.load_baselines(project, peer).unwrap(), Some(b));
    s.remove_baselines(project).unwrap();
    assert_eq!(s.load_baselines(project, peer).unwrap(), None);
    // Removing what isn't there is not an error.
    s.remove_baselines(project).unwrap();
    s.remove_baselines_with(project, peer).unwrap();
}

/// A project that goes to two computers has a record for each.
#[test]
fn a_second_computer_costs_the_first_no_record() {
    let (_d, s) = store();
    let project = Uuid::new_v4();
    let (one, two) = (kept(Uuid::new_v4(), 2), kept(Uuid::new_v4(), 3));
    s.save_baselines(project, &one).unwrap();
    s.save_baselines(project, &two).unwrap();
    let load = |peer| s.load_baselines(project, peer).unwrap();
    assert_eq!(load(one.peer), Some(one.clone()));
    assert_eq!(load(two.peer), Some(two.clone()));
    s.remove_baselines_with(project, one.peer).unwrap();
    assert_eq!(load(one.peer), None);
    assert_eq!(load(two.peer), Some(two));
}

/// `project`, whose last transfer was with `peer`.
fn moved(s: &Store, project: ProjectId, peer: InstanceId, by_peer: bool) {
    let folder = Uuid::new_v4();
    let p = Project {
        id: project,
        name: "web".into(),
        folders: Vec::new(),
        primary: folder,
        commands: Vec::new(),
        last_transfer: Some(TransferRecord {
            at_ms: 9,
            peer,
            direction: Direction::Push,
            files: 1,
            by_peer,
        }),
        description: Default::default(),
    };
    s.save_projects(&[p]).unwrap();
}

/// The older version read past it once another transfer came after it.
#[test]
fn an_outdated_record_of_an_older_version_goes() {
    let (d, s) = store();
    let (project, peer) = (Uuid::new_v4(), Uuid::new_v4());
    let old = d.path().join(old_name(project));
    std::fs::create_dir_all(old.parent().unwrap()).unwrap();
    let was = serde_json::to_vec(&kept(peer, 2)).unwrap();
    for (with, by_peer) in [(peer, true), (Uuid::new_v4(), false)] {
        moved(&s, project, with, by_peer);
        std::fs::write(&old, &was).unwrap();
        assert_eq!(s.load_baselines(project, peer).unwrap(), None);
        assert!(!old.exists());
    }
    // Nor does one count that comes from before the last transfer.
    moved(&s, project, peer, false);
    let before = Baselines {
        at_ms: 8,
        ..kept(peer, 2)
    };
    std::fs::write(&old, serde_json::to_vec(&before).unwrap()).unwrap();
    assert_eq!(s.load_baselines(project, peer).unwrap(), None);
}

/// Versions before had one file for each project, of its last transfer.
#[test]
fn the_record_of_an_older_version_goes_to_the_computer_it_is_of() {
    let (d, s) = store();
    let project = Uuid::new_v4();
    let old = d.path().join(old_name(project));
    std::fs::create_dir_all(old.parent().unwrap()).unwrap();
    let was = kept(Uuid::new_v4(), 2);
    moved(&s, project, was.peer, false);
    let folder = *was.folders.keys().next().unwrap();
    let text =
        serde_json::json!({"peer": was.peer, "at_ms": 9, "folders": {folder.to_string(): [1, 2]}});
    std::fs::write(&old, text.to_string()).unwrap();
    assert_eq!(s.load_baselines(project, Uuid::new_v4()).unwrap(), None);
    assert!(!old.exists());
    assert_eq!(s.load_baselines(project, was.peer).unwrap(), Some(was));

    // One that says nothing goes for good, and so does one that is older
    // than what is there.
    std::fs::write(&old, "{").unwrap();
    let new = kept(Uuid::new_v4(), 5);
    s.save_baselines(project, &new).unwrap();
    assert!(!old.exists());
    let older = kept(new.peer, 4);
    std::fs::write(&old, serde_json::to_vec(&older).unwrap()).unwrap();
    assert_eq!(s.load_baselines(project, new.peer).unwrap(), Some(new));
    assert!(!old.exists());
}
