//! What the answer to a program's pull tells as taken "with no record
//! that the host ever had this computer's copy": what a record shows the
//! host had is not among it, and what no record can hold is.

mod api_support;
mod core_support;
mod pull_support;
mod remote_support;

use api_support::api;
use core_support::start_with_api;
use project_transfer::core::Action;
use pull_support::*;
use remote_support::*;
#[cfg(unix)]
use serde_json::json;

/// The host moved the project with another computer since this one's
/// last pull, so the two share no record any more. What this computer
/// got from the host then, and never touched, is still no work of its
/// own: its record of that pull shows the host had it.
#[test]
fn what_the_host_had_is_not_only_here_after_it_moved_the_project_with_another_computer() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let dt = tempfile::tempdir().unwrap();
    let pair = paired_with_api(dh.path(), ds.path());
    let (id, theirs) = garden(&pair, dh.path());
    let third = pair_with(&pair.host, start_with_api(dt.path()));
    let both = vec![pair.sandbox_id, third.state().me.id];
    pair.host.act(Action::LetPullFiles(id, both));
    pair.host.settle();
    hears_of_pull_files(&third, pair.host_id);
    let (api, third) = (api(&pair.sandbox), api(&third));
    let mine = pulled_to(&pull(&api));

    // The host changes a file and nobody else pulls: nothing to tell.
    write(theirs.join("plan.txt"), "beds and paths");
    let answer = pull(&api);
    assert_eq!(answer["pulled"]["only_here"], 0, "{answer}");

    pull(&third);
    write(theirs.join("plan.txt"), "beds, paths and a pond");
    std::fs::remove_file(theirs.join("data/fetched.csv")).unwrap();
    // Made on this computer since, which no record has.
    write(mine.join("data/own.csv"), "made here, the only copy");
    let answer = pull(&api);
    assert_eq!(tree(&mine), tree(&theirs), "{answer}");
    let host = host_name(&pair);
    says(
        &answer,
        &[only_here(&host) + "  garden/data/own.csv: removed\n"],
    );
    assert_eq!(answer["pulled"]["only_here"], 1, "{answer}");
    assert_eq!(answer["pulled"]["removed"], 2, "{answer}");
}

/// What the ignore list leaves out is never compared or pulled, so no
/// record holds it, and it goes with the folder it is in.
#[test]
fn ignored_files_that_go_with_a_folder_are_told_as_only_here() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (_, theirs) = garden(&pair, dh.path());
    for folder in ["drafts", "notes", "plain"] {
        write(theirs.join(folder).join("a.md"), "both have this");
    }
    let api = api(&pair.sandbox);
    let mine = pulled_to(&pull(&api));
    // Built here: the ignore list leaves `dist` out.
    write(mine.join("drafts/dist/x.bin"), "built here, the only copy");
    write(mine.join("notes/dist/y.bin"), "built here, the only copy");
    for folder in ["drafts", "notes", "plain"] {
        std::fs::remove_dir_all(theirs.join(folder)).unwrap();
    }
    write(theirs.join("notes"), "a file now");
    let answer = pull(&api);
    assert_eq!(tree(&mine), tree(&theirs), "{answer}");
    let host = host_name(&pair);
    says(
        &answer,
        &[
            "  garden/drafts/ (2 files, 1 of them ignored)\n".into(),
            "  garden/plain/ (1 file)\n".into(),
            format!(
                "  garden/notes/ (2 files, 1 of them ignored): {host} has a file of that name\n"
            ),
            only_here(&host),
            "  garden/drafts/: removed\n".into(),
            "  garden/notes/: replaced\n".into(),
        ],
    );
    // `plain` held only what the host had had.
    assert!(!out_of(&answer).contains("garden/plain/: "), "{answer}");
    assert_eq!(answer["pulled"]["only_here"], 2, "{answer}");
}

/// A folder that Finder or Explorer showed holds a file of theirs, and an
/// unfinished transfer leaves a temp file. Nobody made those, so a folder
/// that goes with only them beside what the host had is not something
/// only this computer had.
#[test]
fn what_dropped_into_a_folder_by_itself_does_not_make_it_only_here() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (_, theirs) = garden(&pair, dh.path());
    write(theirs.join("drafts/a.md"), "both have this");
    let api = api(&pair.sandbox);
    let mine = pulled_to(&pull(&api));
    write(mine.join("drafts/.DS_Store"), "Finder's");
    write(mine.join("drafts/sub/Thumbs.db"), "Explorer's");
    write(mine.join("drafts/b.md.pt-tmp"), "half a file");
    std::fs::remove_dir_all(theirs.join("drafts")).unwrap();
    let answer = pull(&api);
    assert!(!mine.join("drafts").exists(), "{answer}");
    says(&answer, &["  garden/drafts/ (".into()]);
    assert_eq!(answer["pulled"]["only_here"], 0, "{answer}");
    assert!(!out_of(&answer).contains("with no record"), "{answer}");
}

/// On a disk that holds one of two names that differ in case, the host's
/// file `Kit` takes the place of this computer's folder `kit`, with all
/// that is in it.
#[test]
fn a_folder_that_goes_for_a_file_of_another_case_is_told_as_only_here() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (_, theirs) = garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    let mine = pulled_to(&pull(&api));
    if !mine.join("PLAN.TXT").exists() {
        eprintln!("this disk tells such names apart and keeps both: nothing goes here");
        return;
    }
    write(mine.join("kit/mine.txt"), "made here, the only copy");
    write(mine.join("kit/more.txt"), "made here too");
    write(theirs.join("Kit"), "a file on the host");
    let answer = pull(&api);
    assert_eq!(read(mine.join("Kit")), "a file on the host");
    let host = host_name(&pair);
    says(
        &answer,
        &[
            format!("  garden/kit/ (2 files): {host} has a file of that name\n"),
            only_here(&host) + "  garden/kit/: replaced\n",
        ],
    );
    assert_eq!(answer["pulled"]["only_here"], 1, "{answer}");
}

/// A link is on record by where it points. One the last pull left is the
/// host's own, also when the host points it elsewhere or removes it.
#[cfg(unix)]
#[test]
fn a_link_the_last_pull_left_is_not_only_here_and_one_made_here_is() {
    use std::os::unix::fs::symlink;
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (_, theirs) = garden(&pair, dh.path());
    for name in ["current", "old"] {
        symlink("plan.txt", theirs.join(name)).unwrap();
    }
    let api = api(&pair.sandbox);
    let mine = pulled_to(&pull(&api));
    let points_to = |name: &str| std::fs::read_link(mine.join(name)).unwrap();
    assert_eq!(points_to("current").to_str(), Some("plan.txt"));

    std::fs::remove_file(theirs.join("current")).unwrap();
    symlink("data", theirs.join("current")).unwrap();
    std::fs::remove_file(theirs.join("old")).unwrap();
    // Made here, where the host makes one that points elsewhere.
    symlink("plan.txt", mine.join("own")).unwrap();
    symlink("data", theirs.join("own")).unwrap();
    let answer = pull(&api);
    assert_eq!(points_to("current").to_str(), Some("data"));
    assert_eq!(points_to("own").to_str(), Some("data"));
    assert!(std::fs::symlink_metadata(mine.join("old")).is_err());
    let host = host_name(&pair);
    says(&answer, &[only_here(&host) + "  garden/own: replaced\n"]);
    assert_eq!(answer["pulled"]["only_here"], 1, "{answer}");
    assert_eq!(answer["pulled"]["removed"], 1, "{answer}");
    // And what it left is on record in turn: nothing differs now.
    let (_, answer) = api.run(json!({ "command": "Pull files" }));
    assert!(out_of(&answer).starts_with("Nothing to pull"), "{answer}");
}
