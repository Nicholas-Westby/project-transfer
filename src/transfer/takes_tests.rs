//! What a pass takes from the disk while its user goes on there.

use super::super::as_scanned::tests::{Passes, found, found_until, put};
use super::super::unlink::tests::link_to_folder;
use super::*;
use crate::transfer::Applier;
use crate::transfer::part_gone::part_gone;
use tokio_util::sync::CancellationToken;

fn write(a: &Applier, rel: &str) -> io::Result<()> {
    let mut file = a.begin_file(rel)?;
    file.write(b"from there")?;
    file.finish(1_700_000_000_000, None).map(drop)
}

/// Its user deleted it, or a program that saves by taking the old file away
/// first is about to put its own there.
#[test]
fn a_file_that_was_taken_away_since_the_scan_is_not_brought_back() {
    let f = found(&[("plan.md", "old"), ("notes/a.md", "a")]);
    std::fs::remove_file(f.root().join("plan.md")).unwrap();
    std::fs::remove_dir_all(f.root().join("notes")).unwrap();
    for rel in ["plan.md", "notes/a.md"] {
        let why = write(&f.applier, rel).unwrap_err().to_string();
        assert!(why.contains("changed just now"), "{rel}: {why}");
        assert!(!f.root().join(rel).exists());
    }
    assert!(f.applier.set_mtime("plan.md", 5).is_err());
    // What goes anyway is gone, and what is new there comes.
    f.applier.remove("plan.md", false).unwrap();
    f.applier.remove("notes", true).unwrap();
    write(&f.applier, "notes/b.md").unwrap();
    // Another name to a disk that tells the two apart.
    write(&f.applier, "Notes/A.md").unwrap();
    assert_eq!(f.read("Notes/A.md"), "from there");
}

/// As its files go one by one, its user saves two of them and makes a new
/// one. Which of them comes first is up to the disk.
#[test]
fn what_comes_into_a_folder_while_it_goes_stays() {
    let p = Passes::over("trip/plan.md", "old");
    for n in 0..50 {
        put(&p.root(), &format!("trip/days/{n}.md"), "old");
    }
    let (takes, trip) = (p.takes(), p.root().join("trip"));
    assert!(takes.as_found(&trip).unwrap());
    let mut last = None;
    let all = each(&trip, &mut |at| {
        if last.is_none() {
            // Not the one whose turn it is: that one was looked at.
            let days = trip.join("days/7.md");
            let days = if at == days {
                trip.join("days/8.md")
            } else {
                days
            };
            std::fs::write(&days, "its user's").unwrap();
            std::fs::write(trip.join("new.md"), "its user's").unwrap();
            last = Some(days);
        }
        takes.one(at, true)
    });
    assert!(!all.unwrap());
    let read = |at: &Path| std::fs::read_to_string(at).unwrap();
    assert_eq!(read(&last.unwrap()), "its user's");
    assert_eq!(read(&trip.join("new.md")), "its user's");
    let left = |at: &str| std::fs::read_dir(trip.join(at)).unwrap().count();
    assert_eq!((left(""), left("days")), (2, 1), "the others went");
    // Of each a version is there.
    assert_eq!(p.kept().len(), 50);
}

/// Stop doesn't wait for a folder with very many files, and what is left of
/// it stays.
#[test]
fn a_folder_stops_going_between_two_files() {
    const FILES: usize = 3_000;
    let p = Passes::over("lib/deep/plan.md", "one");
    for n in 1..FILES {
        std::fs::write(p.root().join(format!("lib/{n}.md")), "x").unwrap();
    }
    let over = CancellationToken::new();
    let takes = p.takes_until(over.clone());
    let lib = p.root().join("lib");
    let gone = std::thread::scope(|s| {
        let gone = s.spawn(|| takes.away(&lib));
        while takes.taken() < 10 && !gone.is_finished() {
            std::hint::spin_loop();
        }
        over.cancel();
        gone.join().unwrap()
    });
    let e = gone.unwrap_err();
    assert!(e.to_string().contains("The transfer was stopped."), "{e}");
    assert!(part_gone(&e), "some of it is gone");
    let left = || {
        let mut files = 0;
        each(&lib, &mut |_| {
            files += 1;
            Ok(false)
        })
        .unwrap();
        files
    };
    let stays = left();
    assert_eq!(takes.taken() as usize + stays, FILES, "each is counted");
    // One that is stopped already takes nothing.
    assert!(takes.away(&lib).is_err());
    assert_eq!(left(), stays);
}

/// An ordinary transfer, which its user looked over, takes a folder as a
/// whole: none of it goes before there is a version of each file.
#[test]
fn a_folder_whose_versions_are_being_kept_stays_whole_once_it_is_over() {
    const FILES: usize = 1_000;
    let p = Passes::over("lib/plan.md", "one");
    for n in 1..FILES {
        put(&p.root(), &format!("lib/{n}.md"), "x");
    }
    let over = CancellationToken::new();
    let applier = Applier::receiving(p.root(), &p.store, &p.project).unwrap();
    let applier = applier.until(over.clone());
    let gone = std::thread::scope(|s| {
        let gone = s.spawn(|| applier.remove("lib", true));
        while applier.kept() < 10 && !gone.is_finished() {
            std::hint::spin_loop();
        }
        over.cancel();
        gone.join().unwrap()
    });
    let e = gone.unwrap_err();
    assert!(e.to_string().contains("The transfer was stopped."), "{e}");
    assert!(!part_gone(&e), "all of it is there");
    let left = std::fs::read_dir(p.root().join("lib")).unwrap().count();
    assert_eq!(left, FILES);
}

/// Its user chose Stop as the last of a file was on its way.
#[test]
fn nothing_gets_its_name_or_goes_once_a_pass_is_over() {
    let over = CancellationToken::new();
    let f = found_until(&[("plan.md", "old"), ("a.md", "a")], over.clone());
    let mut file = f.applier.begin_file("plan.md").unwrap();
    file.write(b"from there").unwrap();
    over.cancel();
    let why = [
        file.finish(1_700_000_000_000, None).map(drop),
        f.applier.remove("a.md", false),
        f.applier.make_dir("plan.md"),
    ];
    for e in why {
        assert_eq!(e.unwrap_err().to_string(), STOPPED);
    }
    assert_eq!((&*f.read("plan.md"), &*f.read("a.md")), ("old", "a"));
    let left = std::fs::read_dir(f.root()).unwrap().count();
    assert_eq!(left, 2, "no temp file is left");
}

/// Windows gives where a link leads with its own separators, and a scan
/// writes it as every computer does.
#[test]
fn a_folder_goes_with_the_links_that_the_scan_found() {
    let p = Passes::over("shed/a.md", "a");
    let to = p.root().with_file_name("elsewhere");
    put(&to, "deep/kept.md", "kept");
    link_to_folder(&p.root().join("shed").join("link"), &to.join("deep"));
    p.begins().remove("shed", true).unwrap();
    assert!(!p.root().join("shed").exists());
    let kept = std::fs::read_to_string(to.join("deep/kept.md"));
    assert_eq!(kept.unwrap(), "kept", "never what a link leads to");
}

/// Git's objects are read-only, and Windows marks a folder with an icon of
/// its own as that.
#[test]
fn read_only_files_and_folders_go_too() {
    let p = Passes::over("shed/deep/a.md", "a");
    let lock = |at: &str| {
        let path = p.root().join(at);
        let mut may = path.metadata().unwrap().permissions();
        may.set_readonly(true);
        std::fs::set_permissions(path, may).unwrap();
    };
    lock("shed/deep/a.md");
    #[cfg(windows)]
    lock("shed/deep");
    p.begins().remove("shed", true).unwrap();
    assert!(!p.root().join("shed").exists());
}

/// One such program after the other saves of an evening would push all else
/// out of the history.
#[test]
fn one_version_is_kept_of_a_file_that_is_taken_away_and_made_anew() {
    let p = Passes::over("plan.md", "made there");
    for n in 1..=20 {
        p.begins().remove("plan.md", false).unwrap();
        p.pass("plan.md", &"x".repeat(n));
    }
    assert_eq!(p.kept(), ["made there".len() as u64]);
    // What its user made there is always kept.
    put(&p.root(), "plan.md", "made there again");
    p.begins().remove("plan.md", false).unwrap();
    assert_eq!(p.kept()[0], "made there again".len() as u64);
}

/// No version stands for the next ones where none was made.
#[test]
fn a_file_with_no_version_is_kept_once_there_is_room() {
    let p = Passes::over("film.bin", &"x".repeat(3 << 20));
    p.limit(1);
    p.pass("film.bin", &"y".repeat(2 << 20));
    assert!(p.kept().is_empty(), "larger than all of the history");
    p.limit(100);
    p.pass("film.bin", "short");
    assert_eq!(p.kept(), [2 << 20]);
}
