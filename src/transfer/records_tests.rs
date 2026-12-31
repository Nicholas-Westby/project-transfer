use super::super::baseline::fingerprint;
use super::*;
use crate::manifest::{Entry, Kind};
use uuid::Uuid;

const HERE: &str = if cfg!(windows) {
    "C:\\dev\\web"
} else {
    "/home/me/web"
};

/// What the other computer, a Mac, sends of its folder at `path`.
fn scan(path: &str) -> FolderScan {
    FolderScan {
        manifest: Default::default(),
        path: path.into(),
        exists: true,
        set_up: true,
        os: Os::MacOs,
        baseline: None,
        baseline_at: None,
    }
}

fn print(rel: &str) -> u64 {
    fingerprint(rel, 1, 7)
}

fn file(rel: &str) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::File {
            size: 1,
            mtime_ms: 7,
            exec: false,
        },
    }
}

/// A record of the file `rel` in `folder`, which was at `places` then.
fn kept(folder: FolderId, rel: &str, places: Option<[&str; 2]>) -> Baselines {
    Baselines {
        folders: [(folder, vec![print(rel)])].into(),
        places: places
            .map(|p| (folder, p.map(String::from)))
            .into_iter()
            .collect(),
        ..Baselines::none(Uuid::new_v4())
    }
}

fn records(kept_by: KeptBy, earlier: Option<Baselines>, unseen: bool) -> Records {
    Records {
        kept_by,
        earlier,
        unseen,
    }
}

/// Which of the two, what the last transfer left and what an earlier one
/// shows, hold `rel`.
fn holds(r: &Records, folder: FolderId, scan: &FolderScan, rel: &str) -> [bool; 2] {
    r.of(folder, Path::new(HERE), scan)
        .map(|both| both.is_some_and(|b| b.holds(rel, 1, 7)))
}

#[test]
fn a_record_counts_unseen_only_while_both_folders_are_where_they_were() {
    let folder = Uuid::new_v4();
    let there = scan("/Users/jo/web");
    let then = [HERE, "/Users/jo/web"];
    for (places, unseen, counts) in [
        (Some(then), true, true),
        // From a version that kept no places.
        (None, true, true),
        (Some([then[0], "/Users/jo/old/web"]), true, false),
        (Some(["/somewhere/else", then[1]]), true, false),
        // Its user sees what is about to go, and may have moved it.
        (Some(["/somewhere/else", "/Users/jo/old/web"]), false, true),
    ] {
        let now = kept(folder, "a.txt", places);
        let r = records(KeptBy::Here(now.clone()), None, unseen);
        assert_eq!(
            holds(&r, folder, &there, "a.txt"),
            [counts, false],
            "{places:?}"
        );
        let r = records(KeptBy::Nobody, Some(now), unseen);
        assert_eq!(
            holds(&r, folder, &there, "a.txt"),
            [false, counts],
            "{places:?}"
        );
    }
}

/// `out.txt` was being taken away from the other computer and `in.txt`
/// brought there as the push broke off. Either copy tells how far that got.
#[test]
fn what_was_on_its_way_is_held_by_what_one_of_the_two_has() {
    let folder = Uuid::new_v4();
    let kept = Baselines {
        underway: [(folder, [vec![], vec![print("out.txt"), print("in.txt")]])].into(),
        ..kept(folder, "a.txt", None)
    };
    let has = |names: &[&str]| Manifest {
        entries: names.iter().map(|rel| file(rel)).collect(),
        ..Default::default()
    };
    let held = |whose, names: &[&str]| {
        let both = held(&kept, folder, &has(names), whose).unwrap();
        ["a.txt", "out.txt", "in.txt"].map(|rel| both.holds(rel, 1, 7))
    };
    // The other computer still has the one and got the other, or neither.
    let all = ["a.txt", "out.txt", "in.txt"];
    assert_eq!(held(Whose::Theirs, &all), [true; 3]);
    assert_eq!(held(Whose::Theirs, &["a.txt"]), [true, false, false]);
    // Here the one was put back, and the other is as it went.
    assert_eq!(held(Whose::Mine, &all), [true, false, false]);
    assert_eq!(held(Whose::Mine, &["a.txt", "in.txt"]), [true, true, false]);
    // Its drive may be away: held by both, all of it would pass for removed.
    assert_eq!(held(Whose::Mine, &[]), [true, false, false]);
    assert_eq!(held(Whose::Theirs, &[]), [true, false, false]);
}

#[test]
fn what_the_other_computer_sends_counts_as_its_own_record_does_here() {
    let folder = Uuid::new_v4();
    let sent = |here: &str, there: &str| FolderScan {
        baseline: Some(vec![print("a.txt")]),
        baseline_at: Some([here.into(), there.into()]),
        ..scan("/Users/jo/web")
    };
    let same = sent(HERE, "/Users/jo/web");
    let r = records(KeptBy::There, None, true);
    assert_eq!(holds(&r, folder, &same, "a.txt"), [true, false]);
    assert_eq!(
        holds(&r, folder, &sent("/x", "/Users/jo/web"), "a.txt"),
        [false; 2]
    );
    assert_eq!(holds(&r, folder, &sent(HERE, "/x"), "a.txt"), [false; 2]);
    // Neither moved it with the other last. Then both of what they still
    // have is proof, and nothing says who changed what since.
    let own = kept(folder, "b.txt", None);
    let r = records(KeptBy::Nobody, Some(own), true);
    assert_eq!(holds(&r, folder, &same, "a.txt"), [false, true]);
    assert_eq!(holds(&r, folder, &same, "b.txt"), [false, true]);
}

/// The transfer between these two was not the last of either.
#[test]
fn a_pass_goes_by_the_record_of_the_two_whoever_moved_the_project_since() {
    let dir = tempfile::tempdir().unwrap();
    let (shared, _events) = crate::net::test_support::shared(dir.path());
    let (folder, there) = (Uuid::new_v4(), scan("/Users/jo/web"));
    let mut web = Project {
        id: Uuid::new_v4(),
        name: "web".into(),
        folders: Vec::new(),
        primary: folder,
        commands: Vec::new(),
        last_transfer: None,
        description: Default::default(),
    };
    let own = kept(folder, "a.txt", Some([HERE, "/Users/jo/web"]));
    let of = |p: &Project| Records::of_pair(&shared, Some(p), own.peer);
    // Nothing here, so the other computer is asked for its own.
    assert!(of(&web).asks());
    let theirs = FolderScan {
        baseline: Some(vec![print("b.txt")]),
        baseline_at: Some([HERE.into(), "/Users/jo/web".into()]),
        ..there.clone()
    };
    assert_eq!(holds(&of(&web), folder, &theirs, "b.txt"), [true, false]);

    shared.store.save_baselines(web.id, &own).unwrap();
    web.last_transfer = Some(crate::model::TransferRecord {
        direction: crate::model::Direction::Pull,
        peer: Uuid::new_v4(),
        at_ms: 9,
        files: 1,
        by_peer: false,
    });
    assert!(!of(&web).asks());
    assert_eq!(holds(&of(&web), folder, &there, "a.txt"), [true, false]);
    // A folder that is somewhere else since can be any copy.
    let moved = scan("/Users/jo/old/web");
    assert_eq!(holds(&of(&web), folder, &moved, "a.txt"), [false; 2]);
}

#[test]
fn a_path_leads_to_one_folder_however_it_is_written() {
    let win = |a, b| same_place(a, b, Os::Windows);
    assert!(win("C:\\Dev\\Web", "c:/dev/web/"));
    assert!(!win("C:\\Dev\\Web", "C:\\Dev\\Web 2"));
    // "é" as one character and as two.
    assert!(same_place("/a/caf\u{e9}", "/a/cafe\u{301}", Os::MacOs));
    assert!(!same_place("/a/Web", "/a/web", Os::Linux));
    assert!(same_place("/a/web/", "/a/web", Os::Linux));
}
