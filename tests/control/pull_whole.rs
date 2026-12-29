//! A pull a program asked for is the whole pull: with nobody to tick a
//! line, this computer's copy ends up like the host's, also where this
//! computer changed it, and the answer says what that took from here.

use crate::api_support::api;
use crate::pull_support::*;
use crate::remote_support::*;
use serde_json::json;
use std::time::Duration;

#[test]
fn what_this_computer_changed_is_pulled_over_and_said() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (_, theirs) = garden(&pair, dh.path());
    write(theirs.join("old.txt"), "to go");
    let api = api(&pair.sandbox);
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    let mine = pulled_to(&answer);
    assert_eq!(tree(&mine), tree(&theirs));

    // Only this computer changed the plan and made a file: a preview
    // would leave both for a person to tick.
    write(mine.join("plan.txt"), "beds and a pond");
    write(mine.join("scratch.txt"), "made here");
    // Both changed the data, the host later.
    write(mine.join("data/fetched.csv"), "7,7,7,7");
    std::thread::sleep(Duration::from_millis(30));
    write(theirs.join("data/fetched.csv"), "9,9,9,9,9");
    write(theirs.join("data/more.csv"), "4,5,6");
    std::fs::remove_file(theirs.join("old.txt")).unwrap();

    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert_eq!(tree(&mine), tree(&theirs), "{answer}");
    assert_eq!(read(mine.join("plan.txt")), "beds");
    assert!(!mine.join("scratch.txt").exists());
    let pulled = &answer["pulled"];
    assert_eq!(
        (&pulled["files"], &pulled["removed"], &pulled["only_here"]),
        (&json!(3), &json!(2), &json!(3)),
        "{answer}"
    );
    let host = pair.host.state().me.name.clone();
    says(
        &answer,
        &[
            format!("Removed from this computer, as {host} doesn't have them:\n"),
            "  garden/old.txt\n".into(),
            "  garden/scratch.txt\n".into(),
            only_here(&host),
            "  garden/plan.txt: replaced\n".into(),
            "  garden/scratch.txt: removed\n".into(),
            // Changed on both, the host later: a preview ticks that line,
            // and this computer's copy was nowhere else all the same.
            "  garden/data/fetched.csv: replaced\n".into(),
        ],
    );
    // What both had and the host removed is no loss, and not among them.
    assert!(!out_of(&answer).contains("old.txt: removed"), "{answer}");

    // Nothing is left to do.
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!(answer["pulled"]["files"], 0, "{answer}");
    assert!(out_of(&answer).starts_with("Nothing to pull"), "{answer}");
}

/// A repository is the host's afterwards, whatever was committed here:
/// half of each would be no repository at all.
#[test]
fn a_repository_becomes_the_hosts_whatever_was_committed_here() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (_, theirs) = garden(&pair, dh.path());
    write(theirs.join(".git/HEAD"), "ref: refs/heads/main\n");
    write(theirs.join(".git/refs/heads/main"), "aaaa\n");
    write(theirs.join(".git/objects/aa/aa"), "the host's first commit");
    let api = api(&pair.sandbox);
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    let mine = pulled_to(&answer);

    // Both commit.
    write(mine.join(".git/refs/heads/main"), "bbbb\n");
    write(mine.join(".git/objects/bb/bb"), "a commit made here");
    std::thread::sleep(Duration::from_millis(30));
    write(theirs.join(".git/refs/heads/main"), "dddd\n");
    write(
        theirs.join(".git/objects/dd/dd"),
        "the host's second commit",
    );
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert_eq!(tree(&mine), tree(&theirs), "{answer}");
    assert_eq!(read(mine.join(".git/refs/heads/main")), "dddd\n");
    assert!(!mine.join(".git/objects/bb").exists());
    // The commit made here is told as one line for the repository.
    let host = pair.host.state().me.name.clone();
    let lines = [
        "  garden/.git/objects/bb/ (1 file)\n".into(),
        only_here(&host) + "  garden/.git/: replaced\n",
    ];
    says(&answer, &lines);
    assert_eq!(answer["pulled"]["only_here"], 1, "{answer}");
}

#[test]
fn a_first_pull_into_a_project_of_the_same_name_makes_it_the_hosts() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    // The sandbox made a project of the same name apart, and nothing
    // records a transfer between the two.
    project(&pair.sandbox, ds.path(), "garden");
    let mine = ds.path().join("src").join("garden");
    write(mine.join("notes.txt"), "mine");
    let (_, theirs) = garden(&pair, dh.path());
    // Saved after the host's: all that says which is newer without a record.
    std::thread::sleep(Duration::from_millis(30));
    write(mine.join("plan.txt"), "my own plan");

    let api = api(&pair.sandbox);
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert_eq!(pulled_to(&answer), mine);
    assert_eq!(tree(&mine), tree(&theirs), "{answer}");
    let pulled = &answer["pulled"];
    assert_eq!(
        (&pulled["files"], &pulled["removed"], &pulled["only_here"]),
        (&json!(2), &json!(1), &json!(2)),
        "{answer}"
    );
    says(
        &answer,
        &[
            "was matched with the project of that name on this computer".into(),
            "  garden/notes.txt\n".into(),
            "  garden/plan.txt: replaced\n".into(),
            "  garden/notes.txt: removed\n".into(),
        ],
    );
}

/// A project new here lands under the Projects folder by its name. A
/// folder already there, in no project, becomes the project's whole.
#[test]
fn a_folder_that_was_here_already_becomes_the_hosts_copy() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (_, theirs) = garden(&pair, dh.path());
    let was_here = ds.path().join("Dev").join("garden");
    write(was_here.join("own.txt"), "not the host's");
    let api = api(&pair.sandbox);
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    let mine = pulled_to(&answer);
    assert_eq!(
        mine.canonicalize().unwrap(),
        was_here.canonicalize().unwrap()
    );
    assert_eq!(tree(&mine), tree(&theirs), "{answer}");
    let host = pair.host.state().me.name.clone();
    says(
        &answer,
        &[
            format!(
                "was on this computer already, with files in it, and is the project's folder \
                 `garden` now. What differed from {host}'s copy was replaced, and what {host} \
                 doesn't have was removed.\n"
            ),
            "  garden/own.txt\n".into(),
            only_here(&host) + "  garden/own.txt: removed\n",
        ],
    );
}

/// On a disk that holds one name whatever its case, a name the host
/// changed only in case takes the old one's place, edited here or not.
#[test]
fn a_name_the_host_changed_in_case_arrives_as_the_host_has_it() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (_, theirs) = garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    let mine = pulled_to(&answer);
    if !mine.join("PLAN.TXT").exists() {
        // This disk tells the two names apart.
        return;
    }
    write(mine.join("plan.txt"), "my edit, only here");
    std::fs::rename(theirs.join("plan.txt"), theirs.join("tmp")).unwrap();
    std::fs::rename(theirs.join("tmp"), theirs.join("Plan.txt")).unwrap();
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert_eq!(tree(&mine), tree(&theirs), "{answer}");
    assert!(tree(&mine).contains_key("Plan.txt"), "{answer}");
    // The edit went with the old name, which the answer says.
    let host = pair.host.state().me.name.clone();
    let line = only_here(&host) + "  garden/Plan.txt: replaced\n";
    says(&answer, &[line]);
}

/// What a command fetched into a folder the ignore list leaves out
/// would be missed without a word.
#[test]
fn what_the_ignore_list_leaves_out_stays_there_and_is_named() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (_, theirs) = garden(&pair, dh.path());
    write(theirs.join("dist/out.bin"), "built");
    write(theirs.join(".DS_Store"), "x");
    let api = api(&pair.sandbox);
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    let pulled = &answer["pulled"];
    assert_eq!(
        (
            &pulled["files"],
            &pulled["ignored"],
            &pulled["ignored_files"]
        ),
        (&json!(2), &json!(["garden/dist"]), &json!(1)),
        "{answer}"
    );
    let mine = pulled_to(&answer);
    assert!(!mine.join("dist").exists());
    says(
        &answer,
        &[
            "this computer's ignore list leaves them out".into(),
            "\n  garden/dist\n".into(),
        ],
    );

    // What it leaves out here stays too, unless the folder around it goes.
    write(mine.join("dist/local.bin"), "built here");
    write(mine.join("drafts/a.md"), "a draft");
    write(mine.join("drafts/dist/x.bin"), "built here too");
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!(read(mine.join("dist/local.bin")), "built here");
    assert!(!mine.join("drafts").exists(), "{answer}");
    let gone = "  garden/drafts/ (2 files, 1 of them ignored)\n";
    says(&answer, &[gone.into()]);
}

/// On such a disk a folder the host renamed only in case stays one
/// folder. What only this computer had in it goes all the same, in the
/// one pull.
#[test]
fn a_folder_the_host_renamed_in_case_is_the_hosts_after_one_pull() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (_, theirs) = garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    let mine = pulled_to(&answer);
    if !mine.join("DATA").exists() {
        // This disk tells the two names apart.
        return;
    }
    write(mine.join("data/scratch.csv"), "made here");
    std::fs::rename(theirs.join("data"), theirs.join("tmp")).unwrap();
    std::fs::rename(theirs.join("tmp"), theirs.join("Data")).unwrap();
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert_eq!(tree(&mine), tree(&theirs), "{answer}");
    assert!(tree(&mine).contains_key("Data/fetched.csv"), "{answer}");
    let host = pair.host.state().me.name.clone();
    let lines = [
        "  garden/data/scratch.csv\n".into(),
        only_here(&host) + "  garden/data/scratch.csv: removed\n",
    ];
    says(&answer, &lines);
}

/// What a Mac's disk also takes for one name: an accent stored as a sign of
/// its own, and "ss" for "ß". Each file is told once, by the host's name.
#[test]
fn a_name_the_host_spells_another_way_is_one_file_in_the_answer() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (_, theirs) = garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    let mine = pulled_to(&answer);
    let (cafe, was_cafe) = ("Caf\u{e9}.md", "Cafe\u{301}.md");
    write(mine.join(was_cafe), "made here");
    if !mine.join(cafe).exists() {
        eprintln!("this disk tells such names apart, so there is nothing to show");
        return;
    }
    write(mine.join("Straße/plan.md"), "made here");
    write(mine.join("Straße/mine.md"), "made here");
    write(theirs.join(cafe), "the host's");
    write(theirs.join("Strasse/plan.md"), "the host's");
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert_eq!(read(mine.join("Strasse/plan.md")), "the host's");
    let pulled = &answer["pulled"];
    assert_eq!(
        (&pulled["files"], &pulled["removed"], &pulled["only_here"]),
        (&json!(2), &json!(1), &json!(3)),
        "{answer}"
    );
    let host = pair.host.state().me.name.clone();
    let lines = [
        "  garden/Straße/mine.md\n".into(),
        only_here(&host)
            + &format!("  garden/{cafe}: replaced\n")
            + "  garden/Strasse/plan.md: replaced\n"
            + "  garden/Straße/mine.md: removed\n",
    ];
    says(&answer, &lines);
    let out = answer["stdout"].as_str().unwrap();
    assert!(!out.contains(was_cafe), "{out}");
}
