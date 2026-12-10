//! A folder a transfer could not remove whole. Removing one goes file by
//! file, so a failure may have come after some of it went: what it took
//! may not call that folder kept.

use super::tests::{failed, file, folder, pull, told, took, update};
use super::*;
use crate::transfer::{Failure, Replaced};

/// The paths told as perhaps gone in part.
fn in_part(all: &[OnlyHere]) -> Vec<&str> {
    let part = all.iter().filter(|w| w.in_part);
    part.map(|w| w.rel.as_str()).collect()
}

/// A line that failed while this computer's folder at its path was going.
fn going(folder: &str, rel: &str) -> Failure {
    Failure {
        part_gone: true,
        ..failed(folder, rel)
    }
}

fn refused(folder: &str, rel: &str) -> Failure {
    Failure {
        place: crate::net::Place::Peer,
        ..failed(folder, rel)
    }
}

fn was_folder(rel: &str) -> Replaced {
    Replaced {
        rel: rel.into(),
        files: 2,
        ignored: 0,
        by: "a file".into(),
        was_folder: true,
    }
}

#[test]
fn a_folder_that_could_not_be_removed_whole_is_told_as_gone_in_part() {
    let changes = vec![
        update("plan.txt"),
        Change::Replace {
            entry: file("docs"),
        },
        Change::RemoveFile("scratch.txt".into()),
        Change::RemoveDir {
            rel: "drafts".into(),
            files: 3,
            ignored: 0,
        },
    ];
    let unproven = ["plan.txt", "docs", "scratch.txt", "drafts"];
    let mut f = folder("garden", changes, &[], &unproven);
    f.replaced = vec![was_folder("docs")];
    let mut p = pull(vec![f]);
    let lines = whole(&mut p);

    let failures = [
        failed("garden", "plan.txt"),
        going("garden", "docs"),
        failed("garden", "scratch.txt"),
        going("garden", "drafts"),
    ];
    let said = took(&lines, &failures);
    // The files are as they were. The folders may not be, whether one
    // was to go or to make way for a file.
    assert_eq!(told(&said), [("docs", true, false), ("drafts", true, true)]);
    assert_eq!(in_part(&said), ["docs", "drafts"]);

    // A line that failed before its folder began to go left it whole: the
    // file is written aside first, and that is what a full disk stops.
    let failures = [failed("garden", "docs"), failed("garden", "drafts")];
    let said = took(&lines, &failures);
    assert_eq!(
        told(&said),
        [("plan.txt", false, false), ("scratch.txt", false, true)]
    );
    assert!(in_part(&said).is_empty(), "{said:?}");

    // The other computer refuses a file before anything here is touched,
    // so the folder it was to replace is whole.
    let failures = [refused("garden", "docs")];
    let said = took(&lines, &failures);
    assert!(in_part(&said).is_empty(), "{said:?}");
    assert!(said.iter().all(|w| w.rel != "docs"), "{said:?}");
    // A failure of the same path in another folder says nothing of it.
    let said = took(&lines, &[failed("site", "drafts")]);
    assert_eq!(said, lines);
}

/// On a disk that holds one name per spelling, the other computer's file
/// `Kit` is written over this one's folder `kit`.
#[test]
fn a_folder_that_goes_for_a_name_of_another_case_is_told_by_its_own() {
    let changes = vec![Change::Add(file("Kit")), Change::Add(file("Readme.md"))];
    let mut f = folder("garden", changes, &[], &["Kit", "Readme.md"]);
    f.replaced = vec![was_folder("kit")];
    let mut p = pull(vec![f]);
    let lines = whole(&mut p);
    // A file written over one of another case keeps the line's name.
    assert_eq!(
        told(&lines),
        [("kit", true, false), ("Readme.md", false, false)]
    );
    assert_eq!((lines[0].line.as_str(), lines[0].in_part), ("Kit", false));
    // A failure names the line, which is how the folder is found.
    let said = took(&lines, &[going("garden", "Kit")]);
    assert_eq!(in_part(&said), ["kit"]);
    assert_eq!(told(&said).len(), 2);
    assert!(in_part(&took(&lines, &[going("garden", "kit")])).is_empty());
}

#[test]
fn a_repository_is_gone_in_part_only_when_none_of_it_was_taken_whole() {
    let inside = Change::RemoveDir {
        rel: ".git/objects/5a".into(),
        files: 1,
        ignored: 0,
    };
    let changes = vec![update(".git/index"), inside];
    let unproven = [".git/index", ".git/objects/5a"];
    let mut p = pull(vec![folder("garden", changes, &[], &unproven)]);
    let lines = whole(&mut p);
    let folder_failed = [going("garden", ".git/objects/5a")];
    let said = took(&lines, &folder_failed);
    // Its index was replaced for sure, which says more.
    assert_eq!(told(&said), [(".git", true, false)]);
    assert!(in_part(&said).is_empty());
    // Whichever of the two lines comes first.
    let mut back = lines.clone();
    back.reverse();
    let said = took(&back, &folder_failed);
    assert_eq!(told(&said), [(".git", true, false)]);
    assert!(in_part(&said).is_empty());

    let both = [
        failed("garden", ".git/index"),
        going("garden", ".git/objects/5a"),
    ];
    let said = took(&lines, &both);
    assert_eq!(told(&said), [(".git", true, false)]);
    assert_eq!(in_part(&said), [".git"]);

    // Its own folder was to go, and went in part.
    let gone = Change::RemoveDir {
        rel: ".git".into(),
        files: 20,
        ignored: 0,
    };
    let mut p = pull(vec![folder("garden", vec![gone], &[], &[".git"])]);
    let lines = whole(&mut p);
    let said = took(&lines, &[going("garden", ".git")]);
    assert_eq!(told(&said), [(".git", true, true)]);
    assert_eq!(in_part(&said), [".git"]);
}
