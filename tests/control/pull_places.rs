//! Where the list says a program's pull would write, and where the pull
//! then writes: the same places, whatever the two computers call the
//! project and its folders. A program is told to look there first.

use crate::api_support::{Api, api};
use crate::pull_support::*;
use crate::remote_support::*;
use project_transfer::core::Action;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Where the list's one entry says a pull would write: each folder's
/// name and place, and whether it is new to the project here.
fn listed(api: &Api) -> Vec<(String, PathBuf, bool)> {
    let (_, list) = api.json("/v1/commands");
    let entry = &list["commands"][0];
    assert!(entry.get("folders_unknown").is_none(), "{list}");
    let places = folders_of(&entry["folders"]).into_iter();
    let new = entry["folders"].as_array().unwrap().iter();
    places
        .zip(new)
        .map(|((name, at), f)| (name, at, f["new"] == true))
        .collect()
}

/// Reads the list, then pulls: the pull's folders are the ones the list
/// named, and afterwards the list names them as the project's.
fn list_then_pull(api: &Api) -> (Vec<(String, PathBuf, bool)>, Value) {
    let said = listed(api);
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    let places = |all: &[(String, PathBuf, bool)]| -> Vec<(String, PathBuf)> {
        all.iter()
            .map(|(n, at, _)| (n.clone(), at.clone()))
            .collect()
    };
    let pulled = folders_of(&answer["pulled"]["folders"]);
    assert_eq!(places(&said), pulled, "{answer}");
    let after = listed(api);
    assert_eq!(places(&after), pulled, "the list after the pull");
    assert!(after.iter().all(|(_, _, new)| !new), "{after:?}");
    (said, answer)
}

fn place(name: &str, at: &Path, new: bool) -> (String, PathBuf, bool) {
    (name.to_string(), at.to_path_buf(), new)
}

/// A project of this computer's own, with one folder at `at`.
fn own_project(pair: &Pair, name: &str, at: &Path) {
    write(at.join("notes.txt"), "mine");
    pair.sandbox.act(Action::CreateProject {
        name: name.into(),
        folder: at.to_path_buf(),
    });
    pair.sandbox.settle();
}

#[test]
fn a_first_pull_matched_by_name_goes_where_the_list_said() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let mine = ds.path().join("src").join("garden");
    own_project(&pair, "garden", &mine);
    let (_, theirs) = garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    let (said, answer) = list_then_pull(&api);
    assert_eq!(said, [place("garden", &mine, false)]);
    assert_eq!(tree(&mine), tree(&theirs), "{answer}");
}

/// The host has two projects of the name, so the pull is not matched
/// with the one here: it makes a project of its own.
#[test]
fn a_pull_that_is_not_matched_goes_where_the_list_said() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let own = ds.path().join("src").join("garden");
    own_project(&pair, "garden", &own);
    // In no project, where the new one's folder goes.
    let loose = ds.path().join("Dev").join("garden");
    write(loose.join("loose.txt"), "in no project, the only copy");
    let (_, theirs) = garden(&pair, dh.path());
    let twin = dh.path().join("src").join("twin");
    std::fs::create_dir_all(&twin).unwrap();
    pair.host.act(Action::CreateProject {
        name: "garden".into(),
        folder: twin,
    });
    pair.host.settle();
    let api = api(&pair.sandbox);
    let (said, answer) = list_then_pull(&api);
    assert_eq!(said, [place("garden", &loose, true)]);
    assert_eq!(tree(&loose), tree(&theirs), "{answer}");
    assert_eq!(read(own.join("notes.txt")), "mine");
    says(&answer, &["  garden/loose.txt: removed\n".into()]);
}

/// Folders are matched by name alone. This computer's folder of another
/// name stays out of it, and the host's gets a place of its own.
#[test]
fn a_folder_of_another_name_gets_the_place_the_list_said() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let own = ds.path().join("work").join("plot");
    own_project(&pair, "garden", &own);
    let loose = ds.path().join("Dev").join("garden").join("garden");
    write(loose.join("loose.txt"), "in no project, the only copy");
    let (_, theirs) = garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    let (said, answer) = list_then_pull(&api);
    assert_eq!(said, [place("garden", &loose, true)]);
    assert_eq!(tree(&loose), tree(&theirs), "{answer}");
    assert_eq!(read(own.join("notes.txt")), "mine");
    says(
        &answer,
        &[
            "  garden/loose.txt: removed\n".into(),
            "Left out folder `plot`: ".into(),
        ],
    );
}

/// A project new to this computer, whose one folder isn't named after
/// it: the list says which folder under the Projects folder it takes.
#[test]
fn a_project_new_here_goes_where_the_list_said() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let theirs = dh.path().join("src").join("app");
    write(theirs.join("main.rs"), "fn main() {}");
    pair.host.act(Action::CreateProject {
        name: "Garden planner".into(),
        folder: theirs.clone(),
    });
    pair.host.settle();
    // Read before the host is asked anything: it can't answer while
    // its state is held.
    let id = pair.host.state().projects[0].id;
    let_pull(&pair, id);
    // This computer's own folder that happens to be called `app`.
    let loose = ds.path().join("Dev").join("app");
    write(loose.join("own.txt"), "in no project, the only copy");
    let api = api(&pair.sandbox);
    let (said, answer) = list_then_pull(&api);
    assert_eq!(said, [place("app", &loose, true)]);
    assert_eq!(tree(&loose), tree(&theirs), "{answer}");
    says(&answer, &["  app/own.txt: removed\n".into()]);
}

/// The host adds a folder. Where it goes here there is one already, in
/// no project, with the very same files: nothing differs, and the pull
/// still has to make it the project's, as its answer says it is.
#[test]
fn a_folder_that_is_alike_already_becomes_the_project_s_all_the_same() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (id, _) = garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!(answer["exit_code"], 0, "{answer}");
    let first = pulled_to(&answer);
    let docs = dh.path().join("src").join("docs");
    write(docs.join("d.txt"), "docs of the host");
    pair.host.act(Action::AddFolder(id, docs.clone()));
    pair.host.settle();
    let planted = ds.path().join("Dev").join("garden 2").join("docs");
    write(planted.join("d.txt"), "docs of the host");
    let at = std::fs::metadata(docs.join("d.txt")).unwrap();
    let mut copy = std::fs::File::options();
    let copy = copy.write(true).open(planted.join("d.txt")).unwrap();
    copy.set_modified(at.modified().unwrap()).unwrap();

    let (said, answer) = list_then_pull(&api);
    assert_eq!(
        said,
        [
            place("garden", &first, false),
            place("docs", &planted, true)
        ]
    );
    assert_eq!(answer["pulled"]["files"], 0, "{answer}");
    let note = format!(
        "Note: {} was on this computer already, with files in it, and is the project's \
         folder `docs` now.",
        planted.display()
    );
    says(&answer, &[note]);
    let s = pair.sandbox.state();
    let folder = |f: &project_transfer::model::Folder| (f.name.clone(), f.local_path.clone());
    let has: Vec<_> = s.project(id).unwrap().folders.iter().map(folder).collect();
    assert_eq!(
        has,
        [
            ("garden".to_string(), Some(first)),
            ("docs".to_string(), Some(planted))
        ]
    );
}

/// The folder a pull makes by the project's name may be one there is, to a
/// disk that ignores case: another project's, which it must not mirror into.
#[test]
fn a_pull_stays_out_of_another_projects_folder_that_differs_only_by_case() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let own = ds.path().join("Dev").join("Garden");
    own_project(&pair, "Allotment", &own);
    let (_, theirs) = garden(&pair, dh.path());
    let (said, answer) = list_then_pull(&api(&pair.sandbox));
    let at = &said[0].1;
    assert_eq!(tree(at), tree(&theirs), "{answer}");
    let mine = std::collections::BTreeMap::from([("notes.txt".into(), "mine".into())]);
    assert_eq!(tree(&own), mine, "{answer}");
}
