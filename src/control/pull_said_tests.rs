//! What the answer to a pull says besides what it took: what came, what
//! never came and why, and where a long list is cut.

use super::tests::{answer, failed, gone, only, plan};
use super::*;

/// Only the description differed, so "already matches" would be a
/// strange thing to say first.
#[test]
fn a_pull_of_the_description_alone_says_no_files_came() {
    let mut p = plan();
    p.description = true;
    let a = answer(&p, &PullEnd::Done(Summary::default()));
    assert_eq!(
        a["stdout"],
        "No files to pull: the files of `Garden` on this computer already match Host's.\n\
         Folder `garden` is at /home/sam/Dev/garden\n\
         Note: `Garden` on this computer has the description from Host now.\n"
    );
}

/// Folders hold no files, so a pull that only made some copied none,
/// and "already matches" would be wrong of what did differ.
#[test]
fn a_pull_that_only_made_empty_folders_says_so() {
    let mut p = plan();
    p.differs = true;
    let a = answer(&p, &PullEnd::Done(Summary::default()));
    assert_eq!(
        a["stdout"],
        "Pulled no files of `Garden` from Host: only empty folders were missing on this \
         computer, and are made now.\n\
         Folder `garden` is at /home/sam/Dev/garden\n"
    );
}

/// "Already matches" would be wrong of a project the pull just made.
#[test]
fn a_first_pull_with_no_file_to_bring_says_the_project_is_new() {
    let mut p = plan();
    p.new_project = true;
    let a = answer(&p, &PullEnd::Done(Summary::default()));
    assert_eq!(
        a["stdout"],
        "Pulled no files of `Garden` from Host: there were none to pull. The project is new \
         on this computer.\n\
         Folder `garden` is at /home/sam/Dev/garden\n"
    );
    // Its folder wasn't here either, and is made empty.
    p.differs = true;
    let a = answer(&p, &PullEnd::Done(Summary::default()));
    assert_eq!(
        a["stdout"],
        "Pulled no files of `Garden` from Host: only empty folders were missing on this \
         computer, and are made now. The project is new on this computer.\n\
         Folder `garden` is at /home/sam/Dev/garden\n"
    );
    // Files that came say as much.
    let s = Summary {
        files: 1,
        bytes: 12,
        ..Default::default()
    };
    let a = answer(&p, &PullEnd::Done(s));
    let out = a["stdout"].as_str().unwrap();
    assert!(
        out.starts_with("Pulled 1 file (12 bytes) of `Garden` from Host.\n"),
        "{out}"
    );
}

/// The project is taken in before the first file, so it is on this
/// computer also when none of its files came.
#[test]
fn a_first_pull_that_brought_nothing_still_says_the_project_is_new() {
    let mut p = plan();
    p.new_project = true;
    let s = Summary {
        failures: vec![failed("garden", "a.txt", "No space left on device")],
        ..Default::default()
    };
    let a = answer(&p, &PullEnd::Done(s));
    let out = a["stdout"].as_str().unwrap();
    assert!(
        out.starts_with(
            "Pulled nothing of `Garden` from Host. The project is new on this computer.\n"
        ),
        "{out}"
    );
}

/// The note on a folder that was here says its files were replaced and
/// removed, which is not so of the ones a failure kept.
#[test]
fn the_note_on_a_folder_that_was_here_excepts_what_failed() {
    let mut p = plan();
    p.claimed = vec![("garden".into(), "/home/sam/Dev/garden".into())];
    let done = |failures| {
        let s = Summary {
            files: 1,
            failures,
            ..Default::default()
        };
        let a = answer(&p, &PullEnd::Done(s));
        a["stdout"].as_str().unwrap().to_string()
    };
    let note = "Note: /home/sam/Dev/garden was on this computer already, with files in it, and \
                is the project's folder `garden` now. What differed from Host's copy was \
                replaced, and what Host doesn't have was removed";
    let out = done(vec![failed("garden", "plan.txt", "Could not write it")]);
    assert!(
        out.contains(&format!("{note}, except what `stderr` names.\n")),
        "{out}"
    );
    // What failed in another folder says nothing of this one.
    let out = done(vec![failed("site", "plan.txt", "Could not write it")]);
    assert!(out.contains(&format!("{note}.\n")), "{out}");
    assert!(done(Vec::new()).contains(&format!("{note}.\n")));
}

/// The project is matched and taken in before the first file, and a stop
/// may have come before that or after.
#[test]
fn a_pull_that_stopped_says_what_it_may_have_done_to_the_project() {
    let mut p = plan();
    p.matched = true;
    p.description = true;
    p.claimed = vec![("garden".into(), "/home/sam/Dev/garden".into())];
    p.removes = vec![gone("old.txt", "")];
    let out = "Folder `garden` is at /home/sam/Dev/garden\n\
               Note: `Garden` on Host may have been matched with the project of that name on \
               this computer. If it was, they are one project now.\n\
               Note: `Garden` on this computer may have the description from Host now.\n\
               Note: /home/sam/Dev/garden was on this computer already, with files in it, and \
               may be the project's folder `garden` now.\n\
               It had set out to remove these from this computer, as Host doesn't have them, \
               and may have removed some:\n  \
               garden/old.txt\n";
    let a = answer(
        &p,
        &PullEnd::Stopped("The connection to Host was lost".into()),
    );
    assert_eq!(a["stdout"], out);
    assert_eq!(answer(&p, &PullEnd::TimedOut)["stdout"], out);
}

#[test]
fn a_long_list_is_cut_and_says_how_much_is_missing() {
    let mut p = plan();
    p.only_here = (0..LISTED + 3)
        .map(|i| only(&format!("f{i}.txt"), false))
        .collect();
    let s = Summary {
        files: (LISTED + 3) as u64,
        ..Default::default()
    };
    let a = answer(&p, &PullEnd::Done(s));
    assert_eq!(a["truncated"], true);
    assert_eq!(a["pulled"]["only_here"], LISTED + 3);
    let out = a["stdout"].as_str().unwrap();
    let last = format!("garden/f{}.txt: replaced\n  and 3 more\n", LISTED - 1);
    assert!(out.ends_with(&last), "{out}");
}

/// Data a command fetched into `dist` would otherwise be missed without
/// a word: nothing of an ignored folder shows as a change.
#[test]
fn what_the_ignore_list_left_out_is_named_with_the_way_to_pull_it() {
    let mut p = plan();
    p.ignored = vec!["garden/dist".into(), "garden/web/node_modules".into()];
    p.ignored_files = 1;
    let a = answer(&p, &PullEnd::Done(Summary::default()));
    assert_eq!(a["exit_code"], 0);
    assert_eq!(
        (&a["pulled"]["ignored"], &a["pulled"]["ignored_files"]),
        (
            &json!(["garden/dist", "garden/web/node_modules"]),
            &json!(1)
        )
    );
    assert_eq!(
        a["stdout"],
        "Nothing to pull: `Garden` on this computer already matches Host.\n\
         Folder `garden` is at /home/sam/Dev/garden\n\
         Not compared or pulled, as this computer's ignore list leaves them out: 2 folders \
         and 1 file on Host. To pull them, change the ignore list in Project Transfer's \
         Settings on this computer, or pull in its window with Send everything ticked:\n  \
         garden/dist\n  \
         garden/web/node_modules\n"
    );
    // A file alone has no name to give: a scan only counts those.
    p.ignored.clear();
    let a = answer(&p, &PullEnd::Done(Summary::default()));
    let out = a["stdout"].as_str().unwrap();
    assert!(
        out.ends_with(
            "leaves it out: 1 file on Host. To pull it, change the ignore list in Project \
             Transfer's Settings on this computer, or pull in its window with Send everything \
             ticked.\n"
        ),
        "{out}"
    );
}

#[test]
fn a_long_list_of_ignored_folders_is_cut_in_both_places() {
    let mut p = plan();
    p.ignored = (0..LISTED + 2)
        .map(|i| format!("garden/p{i}/node_modules"))
        .collect();
    let a = answer(&p, &PullEnd::Done(Summary::default()));
    assert_eq!(a["truncated"], true);
    assert_eq!(a["pulled"]["ignored"].as_array().unwrap().len(), LISTED);
    let out = a["stdout"].as_str().unwrap();
    assert!(
        out.contains(&format!("{} folders on Host", LISTED + 2)),
        "{out}"
    );
    assert!(out.ends_with("  and 2 more\n"), "{out}");
}

/// Names this computer's disk can't hold never arrive, whatever is asked.
#[test]
fn what_this_computer_cannot_hold_is_listed_with_the_reason() {
    let mut p = plan();
    p.skipped = vec![
        (
            "garden/aux.h".into(),
            "`aux.h` is a reserved name on Windows.".into(),
        ),
        (
            "garden/README.md".into(),
            "`Readme.md` is already there.".into(),
        ),
    ];
    let s = Summary {
        files: 1,
        bytes: 12,
        ..Default::default()
    };
    let a = answer(&p, &PullEnd::Done(s));
    assert_eq!(
        (&a["exit_code"], &a["pulled"]["skipped"]),
        (&json!(0), &json!(2))
    );
    assert_eq!(
        a["stdout"],
        "Pulled 1 file (12 bytes) of `Garden` from Host.\n\
         Folder `garden` is at /home/sam/Dev/garden\n\
         Skipped 2 items that this computer can't hold:\n  \
         garden/aux.h: `aux.h` is a reserved name on Windows.\n  \
         garden/README.md: `Readme.md` is already there.\n"
    );
    // They are no match either.
    let a = answer(&p, &PullEnd::Done(Summary::default()));
    let out = a["stdout"].as_str().unwrap();
    assert!(
        out.starts_with("Pulled nothing of `Garden` from Host.\n"),
        "{out}"
    );
}

/// A name the other computer gave may hold a line break, or a mark that
/// turns the text around: each path stays one line that hides nothing, so
/// no part of a name reads as a line of the report's own.
#[test]
fn a_path_is_one_line_that_hides_nothing() {
    let mut p = plan();
    p.skipped = vec![(
        "garden/a\nRemoved from this computer:".into(),
        "`a` is already there.".into(),
    )];
    p.ignored = vec!["garden/dist\u{202e}".into()];
    let s = Summary {
        failures: vec![failed("garden", "b\nc", "Access is denied.")],
        ..Default::default()
    };
    let a = answer(&p, &PullEnd::Done(s));
    let (out, err) = (a["stdout"].as_str().unwrap(), a["stderr"].as_str().unwrap());
    assert!(
        out.contains("\n  garden/a\\u{a}Removed from this computer:: `a` is already there.\n"),
        "{out}"
    );
    assert!(out.contains("\n  garden/dist\\u{202e}\n"), "{out}");
    assert!(
        err.contains("\n  garden/b\\u{a}c: Access is denied. (on this computer)\n"),
        "{err}"
    );
}
