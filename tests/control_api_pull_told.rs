//! What the answer to a program's pull tells of what the pull took from
//! this computer: only what really went, also when the pull failed
//! half-way, and whatever kind of thing it was. A pull that was stopped
//! is in `control_api_pull_stopped.rs`.

mod api_support;
mod core_support;
mod pull_support;
mod remote_support;

use api_support::api;
use core_support::wait;
use project_transfer::core::{ActivityKind, ActivityLine};
use pull_support::*;
use remote_support::*;
use serde_json::json;

/// Two things a preview would show among its warnings and its skipped
/// names: a folder that goes as the host has a file of its name, and a
/// name that can't be removed safely, which stays.
#[cfg(not(windows))]
#[test]
fn what_goes_for_another_kind_and_what_stays_in_place_is_named() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (_, theirs) = garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    let mine = pulled_to(&answer);
    std::fs::remove_file(mine.join("plan.txt")).unwrap();
    write(mine.join("plan.txt/own.md"), "a folder now");
    write(mine.join("back\\slash.txt"), "one name");
    // And a file where the host has a folder.
    std::fs::remove_dir_all(mine.join("data")).unwrap();
    write(mine.join("data"), "a file now");

    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert_eq!(read(mine.join("plan.txt")), "beds");
    assert_eq!(read(mine.join("back\\slash.txt")), "one name");
    let mut left = tree(&mine);
    left.remove("back\\slash.txt");
    assert_eq!(left, tree(&theirs), "{answer}");
    let host = pair.host.state().me.name.clone();
    says(
        &answer,
        &[
            format!("  garden/plan.txt/ (1 file): {host} has a file of that name\n"),
            format!("  garden/data: {host} has a folder of that name\n"),
            // Each by what was here: a folder, and a file.
            only_here(&host),
            "  garden/plan.txt/: replaced\n".into(),
            "  garden/data: replaced\n".into(),
            format!("Left 1 item in place on this computer, though {host} doesn't have it:\n"),
            "  garden/back\\slash.txt: Its name contains a backslash".into(),
        ],
    );
    let pulled = &answer["pulled"];
    assert_eq!(
        (
            &pulled["removed"],
            &pulled["only_here"],
            &pulled["left_in_place"]
        ),
        (&json!(2), &json!(2), &json!(1)),
        "{answer}"
    );
}

/// A folder that was here before the first pull, with a file where the
/// host has a folder: nothing records it, and it goes all the same.
#[test]
fn a_file_that_goes_for_a_folder_on_a_first_pull_is_named() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (_, theirs) = garden(&pair, dh.path());
    let was_here = ds.path().join("Dev").join("garden");
    write(was_here.join("data"), "a file here, the only copy");
    let api = api(&pair.sandbox);
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert_eq!(tree(&pulled_to(&answer)), tree(&theirs), "{answer}");
    let host = pair.host.state().me.name.clone();
    says(
        &answer,
        &[
            format!("  garden/data: {host} has a folder of that name\n"),
            only_here(&host) + "  garden/data: replaced\n",
        ],
    );
    let pulled = &answer["pulled"];
    assert_eq!(
        (&pulled["removed"], &pulled["only_here"]),
        (&json!(1), &json!(1)),
        "{answer}"
    );
}

/// The host has an empty folder where this computer wrote a file: no
/// file comes, and one goes.
#[test]
fn a_file_that_goes_for_an_empty_folder_is_not_called_nothing_to_pull() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (_, theirs) = garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    let mine = pulled_to(&answer);
    std::fs::create_dir_all(theirs.join("notes")).unwrap();
    write(mine.join("notes"), "written here, the only copy");
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert!(mine.join("notes").is_dir(), "{answer}");
    let host = pair.host.state().me.name.clone();
    let first = format!("Pulled no files of `garden` from {host}. Removed 1 item.\n");
    assert!(out_of(&answer).starts_with(&first), "{answer}");
    says(
        &answer,
        &[
            format!("  garden/notes: {host} has a folder of that name\n"),
            only_here(&host) + "  garden/notes: replaced\n",
        ],
    );
    // The window's line warns of it too: nobody was shown that line.
    let took = format!(
        " Removed 1 item. It replaced or removed 1 with no record that {host} ever had it."
    );
    let about = |l: &ActivityLine| l.text.ends_with(&took);
    wait(&pair.sandbox, "the second pull's line", |s| {
        s.activity.iter().any(about)
    });
    let line = pair
        .sandbox
        .state()
        .activity
        .iter()
        .find(|l| about(l))
        .cloned();
    assert_eq!(line.unwrap().kind, ActivityKind::Warn);

    // An empty folder alone brings no file either, and takes nothing.
    std::fs::create_dir_all(theirs.join("empty")).unwrap();
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    let first = format!(
        "Pulled no files of `garden` from {host}: only empty folders were missing on this \
         computer, and are made now.\n"
    );
    assert!(out_of(&answer).starts_with(&first), "{answer}");
    assert!(mine.join("empty").is_dir());
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    assert!(out_of(&answer).starts_with("Nothing to pull"), "{answer}");
}

/// What the pull set out to do is a plan. A file it could not write or
/// remove is still as it was, and no list or count says otherwise.
#[cfg(unix)]
#[test]
fn nothing_a_failure_kept_is_said_to_be_taken() {
    use std::os::unix::fs::PermissionsExt;
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (_, theirs) = garden(&pair, dh.path());
    write(theirs.join("locked/keep.txt"), "k");
    let api = api(&pair.sandbox);
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    let mine = pulled_to(&answer);

    write(mine.join("locked/mine.txt"), "made here");
    write(mine.join("locked/keep.txt"), "edited here, longer");
    write(mine.join("gone.txt"), "made here too");
    // Nothing in the folder can be replaced or removed.
    let locked = mine.join("locked");
    let mode = |m| std::fs::Permissions::from_mode(m);
    std::fs::set_permissions(&locked, mode(0o555)).unwrap();
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    std::fs::set_permissions(&locked, mode(0o755)).unwrap();
    assert_eq!((status, &answer["exit_code"]), (200, &json!(1)), "{answer}");
    assert_eq!(read(mine.join("locked/mine.txt")), "made here");
    assert_eq!(read(mine.join("locked/keep.txt")), "edited here, longer");
    assert!(!mine.join("gone.txt").exists());
    let pulled = &answer["pulled"];
    assert_eq!(
        (&pulled["removed"], &pulled["only_here"], &pulled["failed"]),
        (&json!(1), &json!(1), &json!(2)),
        "{answer}"
    );
    let host = pair.host.state().me.name.clone();
    let out = out_of(&answer);
    let first = format!("Pulled no files of `garden` from {host}. Removed 1 item.\n");
    assert!(out.starts_with(&first), "{out}");
    let removed = format!("Removed from this computer, as {host} doesn't have them:\n");
    says(
        &answer,
        &[
            removed + "  garden/gone.txt\n",
            only_here(&host) + "  garden/gone.txt: removed\n",
        ],
    );
    assert!(!out.contains("locked"), "{out}");
    let err = answer["stderr"].as_str().unwrap();
    assert!(
        err.starts_with("Could not copy or remove 2 items:\n"),
        "{err}"
    );
    for line in [
        "  garden/locked/keep.txt: Could not write it: ",
        "  garden/locked/mine.txt: Could not remove it: ",
        " (on this computer)\n",
    ] {
        assert!(err.contains(line), "{line:?} is not in:\n{err}");
    }

    // Asked again with the folder open, the pull does the rest and says so.
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!(answer["exit_code"], 0, "{answer}");
    assert_eq!(tree(&mine), tree(&theirs), "{answer}");
    says(
        &answer,
        &[
            "  garden/locked/mine.txt: removed\n".into(),
            "  garden/locked/keep.txt: replaced\n".into(),
        ],
    );
}

/// A project whose one folder is empty on the host: the first pull
/// brings no file, and still made the project and its folder here.
#[test]
fn a_first_pull_with_no_file_to_bring_says_what_it_made() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let id = project(&pair.host, dh.path(), "empty");
    let_pull(&pair, id);
    let made = ds.path().join("Dev").join("empty");
    assert!(pair.sandbox.state().projects.is_empty() && !made.exists());
    let api = api(&pair.sandbox);
    let answer = pull(&api);
    assert!(made.is_dir(), "{answer}");
    assert!(pair.sandbox.state().project(id).is_some());
    let host = host_name(&pair);
    let first = format!(
        "Pulled no files of `empty` from {host}: only empty folders were missing on this \
         computer, and are made now. The project is new on this computer.\n"
    );
    assert!(out_of(&answer).starts_with(&first), "{answer}");
    let line = format!(
        "A program on this computer asked to pull `empty` from {host}: only empty folders \
         were missing, and are made now. The project is new on this computer."
    );
    wait(&pair.sandbox, "the pull's line", |s| {
        s.activity.iter().any(|l| l.text == line)
    });
    // Asked again, there is nothing to do and nothing new.
    let answer = pull(&api);
    let first = format!("Nothing to pull: `empty` on this computer already matches {host}.\n");
    assert!(out_of(&answer).starts_with(&first), "{answer}");
}
