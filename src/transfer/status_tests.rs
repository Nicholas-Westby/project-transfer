//! What a status scan counts as changed since the last transfer, and what
//! that count does to the direction.

use super::*;
use crate::model::Folder;
use crate::transfer::baseline::fingerprint;
use std::fs;
use std::path::Path;

fn garden(root: &Path) -> Project {
    let folder = Folder {
        id: uuid::Uuid::from_u128(2),
        name: "garden".into(),
        local_path: Some(root.into()),
    };
    Project {
        id: uuid::Uuid::from_u128(1),
        name: "garden".into(),
        primary: folder.id,
        folders: vec![folder],
        commands: vec![],
        last_transfer: None,
        description: Default::default(),
    }
}

fn everything() -> Matcher {
    Matcher::new(&IgnoreSpec::default()).unwrap()
}

fn scanned(p: &Project, both: Option<&Baselines>) -> Summary {
    let cancel = CancellationToken::new();
    scan(p, Os::current(), &everything(), both, &cancel, None).unwrap()
}

/// The record of a transfer that left the folder as it is now.
fn held(p: &Project) -> Baselines {
    let root = p.folders[0].local_path.as_deref().unwrap();
    let compose = manifest::compose_for(Os::current());
    let files = manifest::scan(root, &everything(), compose)
        .unwrap()
        .entries;
    let prints = files.iter().filter_map(|e| match e.kind {
        Kind::File { size, mtime_ms, .. } => Some(fingerprint(&e.rel, size, mtime_ms)),
        _ => None,
    });
    Baselines {
        peer: uuid::Uuid::from_u128(3),
        at_ms: 0,
        folders: [(p.folders[0].id, prints.collect())].into(),
    }
}

#[test]
fn an_edited_file_counts_once_as_an_added_or_a_removed_one_does() {
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name);
    for name in ["plan.txt", "notes.txt"] {
        fs::write(at(name), "as both had it").unwrap();
    }
    let p = garden(dir.path());
    let both = held(&p);
    let changes = || scanned(&p, Some(&both)).changes;
    assert_eq!(changes(), Some(0));
    // Another size, so that it reads as changed whatever its time says.
    fs::write(at("plan.txt"), "edited since, and longer").unwrap();
    assert_eq!(changes(), Some(1));
    fs::write(at("new.txt"), "added").unwrap();
    assert_eq!(changes(), Some(2));
    fs::remove_file(at("new.txt")).unwrap();
    fs::remove_file(at("notes.txt")).unwrap();
    assert_eq!(changes(), Some(2));
    // With nothing kept from a last transfer there is nothing to count.
    assert_eq!(scanned(&p, None).changes, None);
}

/// Why the count matters: against a side that only knows it changed, one
/// change is a tie, which the newer side wins, and two win outright.
#[test]
fn one_change_here_ties_with_a_change_there_and_the_newer_side_wins() {
    let side = |changes: Option<u64>, newest| Summary {
        digest: [u8::from(changes.is_some()); 32],
        files: 2,
        newest: Some(newest),
        changes,
        last: Some(100),
        description: 0,
    };
    let way = |here: Summary, there: Summary| direction(Some(&here), &there);
    let pull = Some(Direction::Pull);
    let push = Some(Direction::Push);
    assert_eq!(way(side(Some(1), 200), side(None, 300)), pull);
    assert_eq!(way(side(Some(1), 300), side(None, 200)), push);
    assert_eq!(way(side(Some(2), 200), side(None, 300)), push);
    // Nothing changed here since, so whatever differs came from there.
    assert_eq!(way(side(Some(0), 100), side(None, 300)), pull);
}
