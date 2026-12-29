//! A program's transfer of some of a project's files, which leaves every
//! other difference between the two copies as it is.

use crate::api_support::{Api, api};
use crate::core_support::ALL;
use crate::remote_support::*;
use project_transfer::core::{Action, AppCore};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

struct Both {
    pair: Pair,
    api: Api,
    here: PathBuf,
    there: PathBuf,
}

/// Both computers with `notes`, in step at first, then each with changes of
/// its own.
fn apart(dh: &Path, ds: &Path) -> Both {
    let pair = paired_with_api(dh, ds);
    pair.host.act(Action::SetAllows(pair.sandbox_id, ALL));
    pair.host.settle();
    let id = project(&pair.sandbox, ds, "notes");
    let api = api(&pair.sandbox);
    let place = |core: &AppCore| {
        let s = core.state();
        let p = s.projects.iter().find(|p| p.id == id).unwrap();
        p.folders[0].local_path.clone().unwrap()
    };
    let here = place(&pair.sandbox);
    fs::create_dir_all(here.join("src")).unwrap();
    for name in ["src/a.txt", "src/b.txt", "c.txt"] {
        fs::write(here.join(name), "first").unwrap();
    }
    let (_, answer) = api.transfer(json!({ "direction": "push", "project": "notes" }));
    assert_eq!(answer["exit_code"], 0, "{answer}");
    let there = place(&pair.host);
    for name in ["src/b.txt", "c.txt", "theirs.txt"] {
        fs::write(there.join(name), "changed there").unwrap();
    }
    for name in ["src/a.txt", "src/b.txt", "src/new.txt", "c.txt"] {
        fs::write(here.join(name), "mine").unwrap();
    }
    Both {
        pair,
        api,
        here,
        there,
    }
}

fn some(b: &Both, direction: &str, files: Value) -> (u16, Value) {
    let ask = json!({"direction": direction, "project": "notes", "files": files});
    b.api.transfer(ask)
}

#[test]
fn only_the_files_named_go_and_all_else_stays() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let b = apart(dh.path(), ds.path());
    let there = |rel: &str| fs::read_to_string(b.there.join(rel)).unwrap();
    let (code, answer) = some(
        &b,
        "push",
        json!(["src/a.txt", "src/new.txt", "nowhere.txt"]),
    );
    assert_eq!((code, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert_eq!(
        answer["pushed"]["unchanged"],
        json!(["nowhere.txt"]),
        "{answer}"
    );
    assert_eq!(
        (there("src/a.txt"), there("src/new.txt")),
        ("mine".into(), "mine".into())
    );
    for rel in ["src/b.txt", "c.txt", "theirs.txt"] {
        assert_eq!(there(rel), "changed there", "{rel}");
    }
    // A folder is all that is in it, and a pull works the same way.
    let (_, answer) = some(&b, "pull", json!(["src/"]));
    assert_eq!(answer["exit_code"], 0, "{answer}");
    let here = |rel: &str| fs::read_to_string(b.here.join(rel)).unwrap();
    assert_eq!(
        (here("src/b.txt"), here("c.txt")),
        ("changed there".into(), "mine".into())
    );
    assert!(!b.here.join("theirs.txt").exists());
    assert_eq!(b.pair.host.state().projects.len(), 1);
}

#[test]
fn a_path_the_sender_lacks_removes_nothing() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let b = apart(dh.path(), ds.path());
    fs::remove_file(b.here.join("c.txt")).unwrap();
    let (code, answer) = some(&b, "push", json!(["c.txt", "theirs.txt"]));
    assert_eq!(code, 200, "{answer}");
    assert_eq!(
        answer["pushed"]["unchanged"],
        json!(["c.txt", "theirs.txt"]),
        "{answer}"
    );
    assert!(b.there.join("c.txt").exists() && b.there.join("theirs.txt").exists());
}

#[test]
fn paths_out_of_the_project_and_unknown_folders_are_refused() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let b = apart(dh.path(), ds.path());
    for files in [json!(["../up"]), json!(["/top"]), json!([]), json!([""])] {
        let (code, answer) = some(&b, "push", files.clone());
        assert_eq!(code, 400, "{files}: {answer}");
    }
    let ask = json!({"direction":"push","project":"notes","files":["c.txt"],"folder":"web"});
    let (code, answer) = b.api.transfer(ask);
    assert_eq!(code, 400, "{answer}");
    assert!(
        answer["error"].as_str().unwrap().contains("`web`"),
        "{answer}"
    );
    let ask = json!({"direction":"push","project":"notes","folder":"web"});
    assert_eq!(b.api.transfer(ask).0, 400);
}

/// The two are one file on a Mac's disk. By the name that the other computer
/// has it under, this one has no such file, and nothing is removed.
#[test]
fn a_file_spelled_another_way_there_goes_by_the_senders_name() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let b = apart(dh.path(), ds.path());
    let (new, old) = ("Caf\u{e9}.md", "Cafe\u{301}.md");
    fs::write(b.there.join(old), "changed there").unwrap();
    if !b.there.join(new).exists() {
        eprintln!("this disk tells such names apart, so there is nothing to show");
        return;
    }
    fs::write(b.here.join(new), "mine").unwrap();
    let there = || fs::read_to_string(b.there.join(old)).unwrap();
    let (code, answer) = some(&b, "push", json!([old]));
    assert_eq!((code, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    let pushed = &answer["pushed"];
    assert_eq!(
        (&pushed["files"], &pushed["unchanged"]),
        (&json!(0), &json!([old])),
        "{answer}"
    );
    assert_eq!(there(), "changed there");

    let (_, answer) = some(&b, "push", json!([new]));
    let pushed = &answer["pushed"];
    assert_eq!(
        (&pushed["files"], &pushed["removed"], &pushed["only_there"]),
        (&json!(1), &json!(0), &json!(1)),
        "{answer}"
    );
    assert_eq!(pushed["unchanged"], json!([]), "{answer}");
    assert_eq!(there(), "mine");
    for rel in ["src/b.txt", "c.txt", "theirs.txt"] {
        let kept = fs::read_to_string(b.there.join(rel)).unwrap();
        assert_eq!(kept, "changed there", "{rel}");
    }
}
