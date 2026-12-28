use super::*;
use std::fs;
use std::time::{Duration, Instant};

fn write(root: &Path, rel: &str, body: &str) -> PathBuf {
    let at = root.join(rel);
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(&at, body).unwrap();
    at
}

fn file(rel: &str, size: u64) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::File {
            size,
            mtime_ms: 1_600_000_000_000,
            exec: false,
        },
    }
}

fn dir(rel: &str) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::Dir,
    }
}

#[test]
fn a_folder_goes_with_all_that_is_in_it_and_each_folder_first() {
    let d = tempfile::tempdir().unwrap();
    write(d.path(), "beds/south/mint.txt", "mint");
    write(d.path(), "beds/north.txt", "no");
    fs::create_dir(d.path().join("beds/empty")).unwrap();
    let plan = write(d.path(), "plan.txt", "plan");
    let all = [d.path().join("beds"), plan].map(|p| Attached::look(&p).unwrap());
    assert_eq!((all[0].folder, all[0].bytes), (true, None));
    assert_eq!((all[1].folder, all[1].bytes), (false, Some(4)));
    let parcel = gather(&all).unwrap();
    let rels: Vec<&str> = parcel.items.iter().map(|i| i.rel.as_str()).collect();
    let want = [
        "beds",
        "beds/empty",
        "beds/north.txt",
        "beds/south",
        "beds/south/mint.txt",
        "plan.txt",
    ];
    assert_eq!(rels, want);
    assert_eq!((parcel.bytes, parcel.left_out), (10, 0));
    assert_eq!(
        parcel.places[4],
        d.path().join("beds").join("south").join("mint.txt")
    );
}

#[cfg(unix)]
#[test]
fn a_link_in_a_folder_stays_behind_and_is_counted() {
    let d = tempfile::tempdir().unwrap();
    let out = write(d.path(), "secret.txt", "secret");
    write(d.path(), "beds/mint.txt", "mint");
    std::os::unix::fs::symlink(&out, d.path().join("beds/link")).unwrap();
    let beds = Attached::look(&d.path().join("beds")).unwrap();
    let parcel = gather(&[beds]).unwrap();
    assert_eq!((parcel.items.len(), parcel.left_out), (2, 1));
}

#[test]
fn what_another_computer_names_stays_in_the_notes_folder() {
    for bad in ["../up", "/top", "C:/x", "a/../../b", "a//b", "", "."] {
        assert!(check(&[file(bad, 1)], Os::Linux).is_err(), "{bad:?}");
    }
    assert!(check(&[file("in/a", 1)], Os::Linux).is_err(), "no folder");
    assert!(check(&[file("in", 1), file("in/a", 1)], Os::Linux).is_err());
    assert!(check(&[dir("in"), file("in/a", 1)], Os::Linux).is_ok());
    let link = Entry {
        rel: "link".into(),
        kind: Kind::Symlink {
            target: "/etc".into(),
        },
    };
    assert!(check(&[link], Os::Linux).is_err());
    assert!(check(&[file("a", MAX_BYTES), file("b", 1)], Os::Linux).is_err());
    assert!(check(&[file("a", u64::MAX), file("b", 9)], Os::Linux).is_err());
    let many: Vec<Entry> = (0..=MAX_ITEMS).map(|n| file(&n.to_string(), 0)).collect();
    assert!(check(&many, Os::Linux).is_err());
    assert!(check(&many[1..], Os::Linux).is_ok());
}

#[test]
fn names_that_a_disk_takes_for_one_are_refused_where_it_does() {
    let two = [file("Plan.txt", 1), file("plan.txt", 1)];
    assert!(check(&two, Os::Linux).is_ok());
    assert!(check(&two, Os::MacOs).is_err());
    assert!(check(&two, Os::Windows).is_err());
    assert!(check(&[file("in:b", 1)], Os::Windows).is_err());
    // This computer's own rule for paths comes on top, whoever asks.
    #[cfg(not(windows))]
    assert!(check(&[file("in:b", 1)], Os::MacOs).is_ok());
    assert!(check(&[file("nul", 1)], Os::Windows).is_err());
}

#[test]
fn saved_copies_never_replace_anything() {
    let d = tempfile::tempdir().unwrap();
    let from = d.path().join("from");
    write(&from, "beds/mint.txt", "mint");
    write(&from, "plan.txt", "new");
    let to = d.path().join("to");
    write(&to, "plan.txt", "old");
    write(&to, "beds/mine.txt", "mine");
    let all = ["beds", "plan.txt"].map(|n| Attached::look(&from.join(n)).unwrap());
    for _ in 0..2 {
        assert_eq!(copy_into(&all, &to).unwrap(), 2);
    }
    let read = |rel: &str| fs::read_to_string(to.join(rel)).unwrap();
    assert_eq!(
        (read("plan.txt"), read("beds/mine.txt")),
        ("old".into(), "mine".into())
    );
    for n in 2..4 {
        assert_eq!(read(&format!("plan ({n}).txt")), "new");
        assert_eq!(read(&format!("beds ({n})/mint.txt")), "mint");
    }
    // Into the very folder that is copied: what was there is what goes.
    let beds = Attached::look(&from.join("beds")).unwrap();
    assert_eq!(copy_into(&[beds], &from.join("beds")).unwrap(), 1);
}

fn gone(path: &Path) {
    let by = Instant::now() + Duration::from_secs(10);
    while path.exists() {
        assert!(Instant::now() < by, "{} is still there", path.display());
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn received_files_go_with_the_last_note_that_has_them() {
    let home = tempfile::tempdir().unwrap();
    let old = write(home.path(), "scratchpad-files/left/over.txt", "x");
    let shelf = Shelf::open(home.path());
    assert!(!old.exists(), "what an earlier start left goes");
    let items = [dir("beds"), file("beds/mint.txt", 4), file("plan.txt", 2)];
    let kept = shelf.room(&items).unwrap();
    let at = kept.path.clone();
    fs::write(at.join("beds/mint.txt"), "mint").unwrap();
    fs::write(at.join("plan.txt"), "ok").unwrap();
    let all = kept.attached(&items);
    drop(kept);
    let told: Vec<_> = all
        .iter()
        .map(|a| (a.name.as_str(), a.files, a.bytes))
        .collect();
    let want = [("beds", Some(1), Some(4)), ("plan.txt", Some(1), Some(2))];
    assert_eq!(told, want);
    let time = fs::metadata(at.join("plan.txt")).unwrap();
    assert_eq!(manifest::mtime_ms(&time), 1_600_000_000_000);
    let other = all[1].clone();
    drop(all);
    assert!(at.exists());
    drop(other);
    gone(&at);
}

#[test]
fn a_folder_goes_only_so_deep() {
    let deep = |levels: usize| {
        let names = vec!["a"; levels];
        let all = (1..=levels).map(|n| dir(&names[..n].join("/")));
        check(&all.collect::<Vec<_>>(), Os::Linux)
    };
    assert!(deep(MAX_DEPTH).is_ok());
    assert!(deep(MAX_DEPTH + 1).is_err());
}

#[test]
fn a_shelf_that_is_cleared_lets_no_more_in() {
    let home = tempfile::tempdir().unwrap();
    let shelf = Shelf::open(home.path());
    let kept = shelf.room(&[file("a", 1)]).unwrap();
    fs::write(kept.path.join("a"), "a").unwrap();
    shelf.clear();
    assert!(!home.path().join("scratchpad-files").exists());
    assert!(shelf.room(&[file("a", 1)]).is_err());
    assert!(!home.path().join("scratchpad-files").exists());
}

#[test]
fn a_copy_that_fails_leaves_nothing_behind() {
    let t = tempfile::tempdir().unwrap();
    let good = Attached::look(&write(t.path(), "from/good.txt", "good")).unwrap();
    let gone = write(t.path(), "from/gone.txt", "gone");
    let bad = Attached::look(&gone).unwrap();
    fs::remove_file(gone).unwrap();
    let to = t.path().join("to");
    fs::create_dir(&to).unwrap();
    let mine = write(&to, "mine.txt", "mine");
    assert!(copy_into(&[good.clone(), bad], &to).is_err());
    assert_eq!(fs::read_dir(&to).unwrap().count(), 1);
    assert!(mine.exists());
    assert_eq!(copy_into(&[good], &to), Ok(1));
}

#[test]
fn notes_can_only_take_so_much_of_the_disk() {
    let home = tempfile::tempdir().unwrap();
    let shelf = Shelf::open(home.path());
    let kept = shelf.room(&[file("a", 1)]).unwrap();
    assert!(shelf.room(&[file("a", MAX_BYTES + 1)]).is_err());
    let at = kept.path.clone();
    drop(kept);
    gone(&at);
}
