//! What the answer to a pull says it took from this computer: what it
//! removed, what it replaced or removed that only this computer had, and
//! no more than a failure or a stop let it take.

use super::tests::{answer, failed, gone, only, plan};
use super::*;

#[test]
fn what_only_this_computer_had_is_named_with_what_became_of_it() {
    let mut p = plan();
    p.only_here = vec![
        only("plan.txt", false),
        only(".git/index", false),
        only(".git/refs/heads/main", false),
        only("scratch.txt", true),
        only("drafts/", true),
    ];
    p.removes = vec![gone("scratch.txt", ""), gone("drafts/", " (3 files)")];
    let s = Summary {
        files: 3,
        bytes: 12,
        removed: 2,
        ..Default::default()
    };
    let a = answer(&p, &PullEnd::Done(s));
    assert_eq!(
        (&a["exit_code"], &a["pulled"]["only_here"]),
        (&json!(0), &json!(4))
    );
    assert_eq!(
        a["stdout"],
        "Pulled 3 files (12 bytes) of `Garden` from Host. Removed 2 items.\n\
         Folder `garden` is at /home/sam/Dev/garden\n\
         Removed from this computer, as Host doesn't have them:\n  \
         garden/scratch.txt\n  \
         garden/drafts/ (3 files)\n\
         Replaced or removed, with no record that Host ever had this computer's copy:\n  \
         garden/plan.txt: replaced\n  \
         garden/.git/: replaced\n  \
         garden/scratch.txt: removed\n  \
         garden/drafts/: removed\n"
    );
    // A pull that takes nothing of the kind has no such list, and counts none.
    p.only_here.clear();
    let a = answer(&p, &PullEnd::Done(Summary::default()));
    assert_eq!(a["pulled"]["only_here"], 0);
    assert!(!a["stdout"].as_str().unwrap().contains("no record"), "{a}");
    assert!(a["pulled"].get("over_newer").is_none(), "{a}");
}

#[test]
fn what_it_removed_matched_and_took_over_is_named() {
    let mut p = plan();
    p.removes = vec![gone("data/stamp.txt", ""), gone("old/", " (1 file)")];
    p.matched = true;
    p.description = true;
    p.claimed = vec![("garden".into(), "/home/sam/Dev/garden".into())];
    let s = Summary {
        files: 2,
        bytes: 35,
        removed: 2,
        ..Default::default()
    };
    let a = answer(&p, &PullEnd::Done(s));
    assert_eq!(
        a["stdout"],
        "Pulled 2 files (35 bytes) of `Garden` from Host. Removed 2 items.\n\
         Folder `garden` is at /home/sam/Dev/garden\n\
         Note: `Garden` on Host was matched with the project of that name on this computer. \
         They are one project now.\n\
         Note: `Garden` on this computer has the description from Host now.\n\
         Note: /home/sam/Dev/garden was on this computer already, with files in it, and is \
         the project's folder `garden` now. What differed from Host's copy was replaced, \
         and what Host doesn't have was removed.\n\
         Removed from this computer, as Host doesn't have them:\n  \
         garden/data/stamp.txt\n  \
         garden/old/ (1 file)\n"
    );
}

/// The plan is what a pull set out to do. A file it could not write or
/// remove is still as it was, so no list and no count may say otherwise.
#[test]
fn nothing_a_failure_kept_is_said_to_be_taken() {
    let mut p = plan();
    p.removes = vec![gone("scratch.txt", ""), gone("old.txt", "")];
    p.replaces = vec![(gone("notes", ""), "a folder".into())];
    p.only_here = vec![
        only("plan.txt", false),
        only("scratch.txt", true),
        only("old.txt", true),
        only("notes", false),
    ];
    let s = Summary {
        files: 1,
        bytes: 12,
        removed: 1,
        failures: vec![
            failed(
                "garden",
                "plan.txt",
                "Could not write it: Permission denied",
            ),
            failed(
                "garden",
                "old.txt",
                "Could not remove it: Permission denied",
            ),
            failed("garden", "notes", "Could not write it: Permission denied"),
            // Another folder's file of the same name is another file.
            failed(
                "site",
                "scratch.txt",
                "Could not remove it: Permission denied",
            ),
        ],
        ..Default::default()
    };
    let a = answer(&p, &PullEnd::Done(s));
    assert_eq!(
        a["stdout"],
        "Pulled 1 file (12 bytes) of `Garden` from Host. Removed 1 item.\n\
         Folder `garden` is at /home/sam/Dev/garden\n\
         Removed from this computer, as Host doesn't have them:\n  \
         garden/scratch.txt\n\
         Replaced or removed, with no record that Host ever had this computer's copy:\n  \
         garden/scratch.txt: removed\n"
    );
    assert_eq!(
        a["stderr"],
        "Could not copy or remove 4 items:\n  \
         garden/plan.txt: Could not write it: Permission denied (on this computer)\n  \
         garden/old.txt: Could not remove it: Permission denied (on this computer)\n  \
         garden/notes: Could not write it: Permission denied (on this computer)\n  \
         site/scratch.txt: Could not remove it: Permission denied (on this computer)\n"
    );
    let pulled = &a["pulled"];
    assert_eq!(
        (
            &pulled["removed"],
            &pulled["in_part"],
            &pulled["only_here"],
            &pulled["failed"]
        ),
        (&json!(1), &json!(0), &json!(1), &json!(4))
    );
    assert_eq!(a["exit_code"], 1);

    // Nothing at all came or went: the lists are gone with their headings.
    let s = Summary {
        failures: vec![
            failed("garden", "plan.txt", "Could not write it"),
            failed("garden", "scratch.txt", "Could not remove it"),
            failed("garden", "old.txt", "Could not remove it"),
            failed("garden", "notes", "Could not write it"),
        ],
        ..Default::default()
    };
    let a = answer(&p, &PullEnd::Done(s));
    assert_eq!(
        a["stdout"],
        "Pulled nothing of `Garden` from Host.\n\
         Folder `garden` is at /home/sam/Dev/garden\n"
    );
    assert_eq!(
        (&a["pulled"]["removed"], &a["pulled"]["only_here"]),
        (&json!(0), &json!(0))
    );
}

/// How far it came isn't known, and what it took is nowhere else: the
/// answer names all it had set out to take.
#[test]
fn a_pull_that_stopped_names_what_it_may_have_taken() {
    let mut p = plan();
    p.removes = vec![gone("scratch.txt", ""), gone("drafts/", " (3 files)")];
    p.replaces = vec![(gone("docs/", " (2 files)"), "a file".into())];
    p.only_here = vec![
        only("plan.txt", false),
        only(".git/index", false),
        only("scratch.txt", true),
    ];
    let out = "Folder `garden` is at /home/sam/Dev/garden\n\
               It had set out to remove these from this computer, as Host doesn't have them, \
               and may have removed some:\n  \
               garden/scratch.txt\n  \
               garden/drafts/ (3 files)\n  \
               garden/docs/ (2 files): Host has a file of that name\n\
               It had set out to replace or remove these, with no record that Host ever had \
               this computer's copy, and may have:\n  \
               garden/plan.txt: to be replaced\n  \
               garden/.git/: to be replaced\n  \
               garden/scratch.txt: to be removed\n";
    let a = answer(
        &p,
        &PullEnd::Stopped("The connection to Host was lost".into()),
    );
    assert_eq!(a["stdout"], out);
    assert_eq!(a["exit_code"], Value::Null);
    // It counts nothing it can't know.
    assert!(a["pulled"].get("only_here").is_none(), "{a}");
    assert!(a["pulled"].get("removed").is_none(), "{a}");
    assert_eq!(answer(&p, &PullEnd::TimedOut)["stdout"], out);
}

/// A folder goes when the other computer has a file of its name, with no
/// removal line of its own, and some names can't be removed at all.
#[test]
fn what_went_for_another_kind_and_what_stays_in_place_is_named() {
    let mut p = plan();
    p.differs = true;
    p.replaces = vec![
        (gone("docs/", " (2 files)"), "a file".into()),
        (gone("notes", ""), "a folder".into()),
    ];
    p.left_in_place = vec![(
        "garden/a\\b.txt".into(),
        "Its name contains a backslash, so it is left in place. Remove it by hand if it \
         should go."
            .into(),
    )];
    let s = Summary {
        files: 1,
        bytes: 35,
        ..Default::default()
    };
    let a = answer(&p, &PullEnd::Done(s));
    assert_eq!(
        a["stdout"],
        "Pulled 1 file (35 bytes) of `Garden` from Host. Removed 2 items.\n\
         Folder `garden` is at /home/sam/Dev/garden\n\
         Removed from this computer, as Host doesn't have them:\n  \
         garden/docs/ (2 files): Host has a file of that name\n  \
         garden/notes: Host has a folder of that name\n\
         Left 1 item in place on this computer, though Host doesn't have it:\n  \
         garden/a\\b.txt: Its name contains a backslash, so it is left in place. Remove it \
         by hand if it should go.\n"
    );
    assert_eq!(
        (&a["pulled"]["removed"], &a["pulled"]["left_in_place"]),
        (&json!(2), &json!(1))
    );
    // A file that went for a folder with nothing in it brings no file,
    // and is no match that was there already.
    p.replaces.remove(0);
    p.left_in_place.clear();
    let a = answer(&p, &PullEnd::Done(Summary::default()));
    assert_eq!(
        a["stdout"],
        "Pulled no files of `Garden` from Host. Removed 1 item.\n\
         Folder `garden` is at /home/sam/Dev/garden\n\
         Removed from this computer, as Host doesn't have them:\n  \
         garden/notes: Host has a folder of that name\n"
    );
    // With a name left in place, the two copies are no match.
    let mut p = plan();
    p.left_in_place = vec![("garden/a\\b.txt".into(), "It is left in place.".into())];
    let a = answer(&p, &PullEnd::Done(Summary::default()));
    let out = a["stdout"].as_str().unwrap();
    assert!(
        out.starts_with("Pulled nothing of `Garden` from Host.\n"),
        "{out}"
    );
}
