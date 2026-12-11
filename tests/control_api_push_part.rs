//! What the answer to a program's push says of a folder the other
//! computer could not remove whole. That computer removes it file by
//! file, so some of what it held may be gone by the time it fails, and its
//! refusal doesn't say how far it got: this computer names such a folder
//! as one that may be gone in part, as a pull does of its own.
#![cfg(unix)]

mod api_support;
mod core_support;
mod pull_support;
mod remote_support;

use api_support::{Api, api};
use core_support::ALL;
use project_transfer::core::{Action, ActivityKind};
use pull_support::*;
use remote_support::*;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Twenty files and one in a subfolder nothing can be removed from, all
/// made on the host, in `dir`. Returns the subfolder.
fn work_in(dir: &Path) -> PathBuf {
    for n in 0..20 {
        write(dir.join(format!("a{n}.md")), "work made there");
    }
    write(dir.join("sub/b.md"), "in a folder that can't change");
    dir.join("sub")
}

const IN_PART: &str =
    "Could not remove these folders whole, and some of what was in them may be gone:\n";

/// `notes`, made here, pushed to the host once. Returns the host's copy.
fn pushed_once(pair: &Pair, ds: &Path, api: &Api) -> PathBuf {
    pair.host.act(Action::SetAllows(pair.sandbox_id, ALL));
    pair.host.settle();
    project(&pair.sandbox, ds, "notes");
    write(ds.join("src/notes/plan.txt"), "beds");
    let (status, answer) = api.transfer(json!({ "direction": "push", "project": "notes" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    folders_of(&answer["pushed"]["folders"])[0].1.clone()
}

/// A push that failed in part.
fn push(api: &Api) -> Value {
    let (status, answer) = api.transfer(json!({ "direction": "push", "project": "notes" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(1)), "{answer}");
    answer
}

fn only_there(host: &str) -> String {
    format!("Replaced or removed, with no record that this computer ever had {host}'s copy:\n")
}

#[test]
fn a_folder_the_other_computer_could_not_remove_whole_is_named_as_gone_in_part() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let api = api(&pair.sandbox);
    let theirs = pushed_once(&pair, ds.path(), &api);

    let sub = work_in(&theirs.join("drafts"));
    let held = lock(&sub);
    let answer = push(&api);
    drop(held);
    assert_eq!(read(sub.join("b.md")), "in a folder that can't change");
    let host = host_name(&pair);
    let out = out_of(&answer);
    let first = format!("Pushed no files of `notes` to {host}. Could not remove 1 folder whole.\n");
    assert!(out.starts_with(&first), "{out}");
    says(
        &answer,
        &[
            format!("{IN_PART}  notes/drafts/ (21 files)\n"),
            only_there(&host) + "  notes/drafts/: some of what was in it may be gone\n",
        ],
    );
    assert!(!out.contains("Removed from"), "{out}");
    let pushed = &answer["pushed"];
    assert_eq!(
        (
            &pushed["removed"],
            &pushed["in_part"],
            &pushed["only_there"],
            &pushed["failed"]
        ),
        (&json!(0), &json!(1), &json!(1), &json!(1)),
        "{answer}"
    );
    let err = answer["stderr"].as_str().unwrap();
    assert!(err.contains("  notes/drafts: "), "{err}");

    // The window's line warns of it too.
    let (kind, line) = strip(&pair.sandbox).pop().unwrap();
    assert_eq!(kind, ActivityKind::Warn, "{line}");
    let told = "Could not remove 1 folder whole, and some of what was in it may be gone.";
    assert!(line.contains(told), "{line}");
    assert!(!line.contains("nothing was pushed"), "{line}");
}

/// A folder goes the same way where this computer has a file of its name.
#[test]
fn a_folder_a_pushed_file_could_not_take_the_place_of_whole_is_named_too() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let api = api(&pair.sandbox);
    let theirs = pushed_once(&pair, ds.path(), &api);

    std::fs::remove_file(theirs.join("plan.txt")).unwrap();
    let sub = work_in(&theirs.join("plan.txt"));
    let held = lock(&sub);
    let answer = push(&api);
    drop(held);
    assert!(theirs.join("plan.txt").is_dir(), "{answer}");
    let host = host_name(&pair);
    let out = out_of(&answer);
    let first = format!("Pushed no files of `notes` to {host}. Could not remove 1 folder whole.\n");
    assert!(out.starts_with(&first), "{out}");
    says(
        &answer,
        &[
            format!(
                "{IN_PART}  notes/plan.txt/ (21 files): this computer has a file of that name\n"
            ),
            only_there(&host) + "  notes/plan.txt/: some of what was in it may be gone\n",
        ],
    );
    let pushed = &answer["pushed"];
    assert_eq!(
        (
            &pushed["files"],
            &pushed["removed"],
            &pushed["in_part"],
            &pushed["only_there"]
        ),
        (&json!(0), &json!(0), &json!(1), &json!(1)),
        "{answer}"
    );
}
