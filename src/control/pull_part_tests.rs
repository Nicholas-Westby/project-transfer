//! What the answer to a pull says of a folder it could not remove whole.
//! Removing one goes file by file, so some of what was in it may be
//! gone: it is neither removed nor as it was, and is named as that.

use super::tests::{answer, failed, gone, only, plan};
use super::*;
use crate::net::Place;
use crate::transfer::Failure;

/// A line that failed while this computer's folder at its path was going.
fn going(folder: &str, rel: &str, why: &str) -> Failure {
    Failure {
        part_gone: true,
        ..failed(folder, rel, why)
    }
}

const IN_PART: &str =
    "Could not remove these folders whole, and some of what was in them may be gone:\n";

#[test]
fn a_folder_it_could_not_remove_whole_is_named_as_gone_in_part() {
    let mut p = plan();
    p.removes = vec![gone("scratch.txt", ""), gone("drafts/", " (3 files)")];
    p.replaces = vec![(gone("docs/", " (2 files)"), "a file".into())];
    p.only_here = vec![
        only("scratch.txt", true),
        only("drafts/", true),
        only("docs/", false),
    ];
    let s = Summary {
        files: 1,
        bytes: 12,
        removed: 1,
        failures: vec![
            going("garden", "drafts", "Could not remove it: Permission denied"),
            going("garden", "docs", "Could not write it: Permission denied"),
        ],
        ..Default::default()
    };
    let a = answer(&p, &PullEnd::Done(s));
    assert_eq!(
        a["stdout"],
        format!(
            "Pulled 1 file (12 bytes) of `Garden` from Host. Removed 1 item. Could not remove \
             2 folders whole.\n\
             Folder `garden` is at /home/sam/Dev/garden\n\
             Removed from this computer, as Host doesn't have them:\n  \
             garden/scratch.txt\n\
             {IN_PART}  \
             garden/drafts/ (3 files)\n  \
             garden/docs/ (2 files): Host has a file of that name\n\
             Replaced or removed, with no record that Host ever had this computer's copy:\n  \
             garden/scratch.txt: removed\n  \
             garden/drafts/: some of what was in it may be gone\n  \
             garden/docs/: some of what was in it may be gone\n"
        )
    );
    let pulled = &a["pulled"];
    assert_eq!(
        (
            &pulled["removed"],
            &pulled["in_part"],
            &pulled["only_here"],
            &pulled["failed"]
        ),
        (&json!(1), &json!(2), &json!(3), &json!(2))
    );
    assert_eq!(a["exit_code"], 1);
}

/// With nothing else that came or went, the first line would say that
/// nothing was pulled, of a folder that may have lost most of its files.
#[test]
fn a_folder_gone_in_part_is_not_nothing() {
    let mut p = plan();
    p.removes = vec![gone("drafts/", " (21 files)")];
    let s = Summary {
        failures: vec![going("garden", "drafts", "Could not remove it")],
        ..Default::default()
    };
    let a = answer(&p, &PullEnd::Done(s));
    assert_eq!(
        a["stdout"],
        format!(
            "Pulled no files of `Garden` from Host. Could not remove 1 folder whole.\n\
             Folder `garden` is at /home/sam/Dev/garden\n\
             {IN_PART}  \
             garden/drafts/ (21 files)\n"
        )
    );
    // One the record shows the other computer had is in that list alone.
    assert_eq!(
        (&a["pulled"]["in_part"], &a["pulled"]["only_here"]),
        (&json!(1), &json!(0))
    );
}

/// The other computer refuses a file before anything here is touched.
#[test]
fn a_folder_the_other_computer_s_refusal_kept_is_as_it_was() {
    let mut p = plan();
    p.replaces = vec![(gone("docs/", " (2 files)"), "a file".into())];
    p.only_here = vec![only("docs/", false)];
    let refused = Failure {
        place: Place::Peer,
        ..failed("garden", "docs", "It is no longer a file here.")
    };
    let s = Summary {
        failures: vec![refused],
        ..Default::default()
    };
    let a = answer(&p, &PullEnd::Done(s));
    assert_eq!(
        a["stdout"],
        "Pulled nothing of `Garden` from Host.\n\
         Folder `garden` is at /home/sam/Dev/garden\n"
    );
    let pulled = &a["pulled"];
    assert_eq!(
        (&pulled["in_part"], &pulled["only_here"], &pulled["failed"]),
        (&json!(0), &json!(0), &json!(1))
    );
}

/// A file is written aside and renamed in, and written before a folder
/// of its name goes. So a line that failed with no folder going left its
/// path whole, be it a file or a folder: a full disk takes nothing.
#[test]
fn only_a_failure_while_a_folder_went_can_have_taken_part_of_one() {
    let mut p = plan();
    p.removes = vec![gone("old.txt", "")];
    p.replaces = vec![
        (gone("notes", ""), "a folder".into()),
        (gone("docs/", " (2 files)"), "a file".into()),
    ];
    p.only_here = vec![only("docs/", false)];
    let s = Summary {
        failures: vec![
            failed("garden", "old.txt", "Could not remove it"),
            failed("garden", "notes", "Could not create the folder"),
            failed(
                "garden",
                "docs",
                "Could not write it: No space left on device",
            ),
        ],
        ..Default::default()
    };
    let a = answer(&p, &PullEnd::Done(s));
    let pulled = &a["pulled"];
    assert_eq!(
        (&pulled["in_part"], &pulled["only_here"], &pulled["failed"]),
        (&json!(0), &json!(0), &json!(3))
    );
    let out = a["stdout"].as_str().unwrap();
    assert!(out.starts_with("Pulled nothing of `Garden` from Host.\n"));
    assert!(
        !out.contains("whole") && !out.contains("may be gone"),
        "{out}"
    );
}
