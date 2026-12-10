//! What the answer to a program's pull says of a folder the pull could
//! not remove whole, and that a failure is told of the folder it was in.
//! Removing a folder goes file by file, so one that fails may be gone in
//! part, which no word of "nothing" or "as it was" may hide.
#![cfg(unix)]

mod api_support;
mod core_support;
mod pull_support;
mod remote_support;

use api_support::api;
use core_support::wait;
use project_transfer::core::{Action, ActivityKind};
use pull_support::*;
use remote_support::*;
use serde_json::json;
use std::path::Path;

/// Twenty files and one in a subfolder nothing can be removed from, all
/// made on this computer, in `dir`. Returns the subfolder.
fn work_in(dir: &Path) -> std::path::PathBuf {
    for n in 0..20 {
        write(dir.join(format!("a{n}.md")), "work made here");
    }
    write(dir.join("sub/b.md"), "in a folder that can't change");
    dir.join("sub")
}

/// How a folder's files are counted in an answer.
fn files(n: usize) -> String {
    match n {
        1 => "1 file".to_string(),
        n => format!("{n} files"),
    }
}

const IN_PART: &str =
    "Could not remove these folders whole, and some of what was in them may be gone:\n";

#[test]
fn a_folder_it_could_not_remove_whole_is_named_as_gone_in_part() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let _ = garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    let mine = pulled_to(&answer);

    let sub = work_in(&mine.join("drafts"));
    let held = lock(&sub);
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    drop(held);
    assert_eq!((status, &answer["exit_code"]), (200, &json!(1)), "{answer}");
    // The one that can't go is here, whatever went before its turn came.
    assert_eq!(read(sub.join("b.md")), "in a folder that can't change");
    let host = host_name(&pair);
    let out = out_of(&answer);
    let first =
        format!("Pulled no files of `garden` from {host}. Could not remove 1 folder whole.\n");
    assert!(out.starts_with(&first), "{out}");
    says(
        &answer,
        &[
            format!("{IN_PART}  garden/drafts/ (21 files)\n"),
            only_here(&host) + "  garden/drafts/: some of what was in it may be gone\n",
        ],
    );
    assert!(!out.contains("Removed from this computer"), "{out}");
    let pulled = &answer["pulled"];
    assert_eq!(
        (
            &pulled["removed"],
            &pulled["in_part"],
            &pulled["only_here"],
            &pulled["failed"]
        ),
        (&json!(0), &json!(1), &json!(1), &json!(1)),
        "{answer}"
    );
    let err = answer["stderr"].as_str().unwrap();
    assert!(
        err.contains("  garden/drafts: Could not remove it: "),
        "{err}"
    );

    // The window's line warns of it too, and says what failed.
    let (kind, line) = strip(&pair.sandbox).pop().unwrap();
    assert_eq!(kind, ActivityKind::Warn, "{line}");
    let told = format!(
        " Could not remove 1 folder whole, and some of what was in it may be gone. It replaced \
         or removed 1, in whole or in part, with no record that {host} ever had it. 1 could not \
         be copied or removed; open the log folder in Settings to see why."
    );
    assert!(line.ends_with(&told), "{line}");
    assert!(!line.contains("nothing was pulled"), "{line}");

    // Asked again with the folder open, the pull removes what is left of
    // it, and counts only that.
    let left = tree(&mine.join("drafts")).len();
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!(answer["exit_code"], 0, "{answer}");
    assert!(!mine.join("drafts").exists(), "{answer}");
    let gone = format!("  garden/drafts/ ({})\n", files(left));
    says(&answer, &[gone, "  garden/drafts/: removed\n".into()]);
}

/// A folder goes the same way where the host has a file of its name.
#[test]
fn a_folder_a_host_file_could_not_take_the_place_of_whole_is_named_too() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let _ = garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    let mine = pulled_to(&answer);

    std::fs::remove_file(mine.join("plan.txt")).unwrap();
    let sub = work_in(&mine.join("plan.txt"));
    let held = lock(&sub);
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    drop(held);
    assert_eq!((status, &answer["exit_code"]), (200, &json!(1)), "{answer}");
    assert!(mine.join("plan.txt").is_dir(), "{answer}");
    let host = host_name(&pair);
    let out = out_of(&answer);
    let first =
        format!("Pulled no files of `garden` from {host}. Could not remove 1 folder whole.\n");
    assert!(out.starts_with(&first), "{out}");
    says(
        &answer,
        &[
            format!("{IN_PART}  garden/plan.txt/ (21 files): {host} has a file of that name\n"),
            only_here(&host) + "  garden/plan.txt/: some of what was in it may be gone\n",
        ],
    );
    let pulled = &answer["pulled"];
    assert_eq!(
        (
            &pulled["files"],
            &pulled["removed"],
            &pulled["in_part"],
            &pulled["only_here"]
        ),
        (&json!(0), &json!(0), &json!(1), &json!(1)),
        "{answer}"
    );
    let err = answer["stderr"].as_str().unwrap();
    assert!(
        err.contains("  garden/plan.txt: Could not write it: "),
        "{err}"
    );
}

/// The file is written aside before the folder of its name goes. One
/// that can't be, here in a project folder nothing can be made in, never
/// reached the folder: it is whole, and no word says it may not be.
#[test]
fn a_folder_a_host_file_never_reached_is_whole_and_told_as_left() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let _ = garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    let mine = pulled_to(&answer);

    std::fs::remove_file(mine.join("plan.txt")).unwrap();
    work_in(&mine.join("plan.txt"));
    let before = tree(&mine.join("plan.txt"));
    let held = lock(&mine);
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    drop(held);
    assert_eq!((status, &answer["exit_code"]), (200, &json!(1)), "{answer}");
    assert_eq!(tree(&mine.join("plan.txt")), before, "{answer}");
    let out = out_of(&answer);
    let first = format!("Pulled nothing of `garden` from {}.\n", host_name(&pair));
    assert!(out.starts_with(&first), "{out}");
    assert!(
        !out.contains("whole") && !out.contains("may be gone"),
        "{out}"
    );
    let pulled = &answer["pulled"];
    assert_eq!(
        (
            &pulled["removed"],
            &pulled["in_part"],
            &pulled["only_here"],
            &pulled["failed"]
        ),
        (&json!(0), &json!(0), &json!(0), &json!(1)),
        "{answer}"
    );
    let err = answer["stderr"].as_str().unwrap();
    assert!(
        err.contains("  garden/plan.txt: Could not write it: "),
        "{err}"
    );
    let (_, line) = strip(&pair.sandbox).pop().unwrap();
    assert!(!line.contains("whole"), "{line}");
}

/// Two folders with the same path in each: what failed in one says
/// nothing of the other, whichever comes first.
#[test]
fn a_failure_is_told_of_the_folder_it_was_in() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let id = project(&pair.host, dh.path(), "garden");
    let docs = dh.path().join("src").join("docs");
    write(dh.path().join("src/garden/sub/keep.txt"), "k");
    write(docs.join("sub/keep.txt"), "k");
    pair.host.act(Action::AddFolder(id, docs));
    pair.host.settle();
    let_pull(&pair, id);
    let api = api(&pair.sandbox);
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    let at = folders_of(&answer["pulled"]["folders"]);
    assert_eq!(at.len(), 2, "{answer}");

    for stuck in [1, 0] {
        let (other, _) = &at[1 - stuck];
        let (name, path) = &at[stuck];
        for (_, path) in &at {
            write(path.join("sub/mine.txt"), "made here");
        }
        let held = lock(&path.join("sub"));
        let (_, answer) = api.run(json!({ "command": "Pull files" }));
        drop(held);
        assert_eq!(answer["exit_code"], 1, "{answer}");
        assert_eq!(read(path.join("sub/mine.txt")), "made here");
        let (out, err) = (out_of(&answer), answer["stderr"].as_str().unwrap());
        says(
            &answer,
            &[
                format!("  {other}/sub/mine.txt\n"),
                format!("  {other}/sub/mine.txt: removed\n"),
            ],
        );
        assert!(!out.contains(&format!("  {name}/sub/mine.txt")), "{out}");
        let failed = format!("  {name}/sub/mine.txt: Could not remove it");
        assert!(err.contains(&failed), "{err}");
        assert!(!err.contains(&format!("  {other}/")), "{err}");
        // The next round starts from two copies like the host's.
        let (_, answer) = api.run(json!({ "command": "Pull files" }));
        assert_eq!(answer["exit_code"], 0, "{answer}");
    }
}

/// A folder that was here already, in no project, where nothing could
/// change: its Note claims no replacing or removing that didn't happen.
#[test]
fn the_note_on_a_folder_that_was_here_excepts_what_failed() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let _ = garden(&pair, dh.path());
    let was_here = ds.path().join("Dev").join("garden");
    write(was_here.join("own.txt"), "not the host's");
    write(
        was_here.join("plan.txt"),
        "my own plan, longer than the host's",
    );
    let before = tree(&was_here);
    let held = lock(&was_here);
    let api = api(&pair.sandbox);
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    drop(held);
    assert_eq!((status, &answer["exit_code"]), (200, &json!(1)), "{answer}");
    assert_eq!(tree(&was_here), before, "{answer}");
    let host = host_name(&pair);
    let note = format!(
        "was on this computer already, with files in it, and is the project's folder `garden` \
         now. What differed from {host}'s copy was replaced, and what {host} doesn't have was \
         removed, except what `stderr` names.\n"
    );
    says(&answer, &[note]);
    assert_eq!(answer["pulled"]["failed"], 4, "{answer}");
    // The window's line no longer calls a failed removal a copy.
    let (_, line) = strip(&pair.sandbox).pop().unwrap();
    let told = " 4 could not be copied or removed; open the log folder in Settings to see why.";
    assert!(line.ends_with(told), "{line}");
    wait(&pair.sandbox, "the place to be free", |s| {
        s.by_program.is_none()
    });
}
