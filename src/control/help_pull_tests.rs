//! The help's part on Pull files, held to what the API lists and answers
//! for one.

use super::tests::{ends, examples, keys, offer, text};
use crate::control::commands::listed;
use crate::control::ends::with_ends;
use crate::control::job::Job;
use crate::control::pull::{Here, Planned, PullEnd, Theirs, pull_result, with_places};
use crate::control::run::RunBody;
use crate::model::Direction;
use crate::protocol::{RemoteFolder, RemoteProject};
use crate::remote_commands::PULL_FILES;
use crate::transfer::Summary;
use serde_json::{Value, json};

#[test]
fn the_examples_of_pull_files_are_what_the_api_lists_and_answers() {
    let blocks = examples();
    let cmd = offer("Pull files", "", Some(PULL_FILES));
    let (me, there) = ends();
    // The entry, word for word: its description is the app's own. The
    // project is on this computer already, with its one folder.
    let app = uuid::Uuid::from_u128(1);
    let mine = crate::model::Project {
        id: cmd.command.project,
        name: "garden-planner".into(),
        folders: vec![crate::model::Folder {
            id: app,
            name: "app".into(),
            local_path: Some("/home/me/Dev/garden-planner/app".into()),
        }],
        primary: app,
        commands: Vec::new(),
        last_transfer: None,
        description: Default::default(),
    };
    let info = RemoteProject {
        name: "garden-planner".into(),
        folders: vec![RemoteFolder {
            id: app,
            name: "app".into(),
            path: Some("/Users/sam/garden-planner/app".into()),
            home_hint: None,
            shown: None,
        }],
        primary: app,
        description: Default::default(),
        last_with_you: false,
    };
    let entry_with = |projects: &[crate::model::Project], said: Result<(), String>| {
        let here = Here {
            projects,
            projects_folder: std::path::Path::new("/home/me/Dev"),
        };
        let theirs = said.map(|()| Theirs {
            projects: &[],
            info: &info,
        });
        let entry = with_places(listed(&cmd), &cmd, &here, theirs);
        with_ends(entry, Direction::Pull, &me, &there)
    };
    let entry = entry_with(std::slice::from_ref(&mine), Ok(()));
    let shown = &blocks[5];
    assert_eq!(keys(shown), keys(&entry));
    for key in [
        "name",
        "description",
        "command",
        "inputs",
        "builtin",
        "runs_on",
        "folders",
        "projects_folder",
    ] {
        assert_eq!(shown[key], entry[key], "{key}");
    }
    // The folder it shows is the one its answer below says the files are in.
    assert_eq!(shown["folders"], blocks[6]["pulled"]["folders"]);
    // What an entry has only at times, the text names: a folder the
    // project has no place for yet, and why no folder can be named.
    let text = text();
    let new_here = entry_with(&[], Ok(()));
    assert_eq!(new_here["folders"][0]["new"], true, "{new_here}");
    assert!(
        text.contains("- A folder with `\"new\": true` is one"),
        "{text}"
    );
    let unknown = entry_with(&[], Err("It didn't say.".into()));
    let unlike = |a: &Value, b: &Value| -> Vec<String> {
        let (a, b) = (keys(a), keys(b));
        a.into_iter().filter(|k| !b.contains(k)).collect()
    };
    assert_eq!(unlike(&unknown, &entry), ["folders_unknown"]);
    assert_eq!(unlike(&entry, &unknown), ["folders"]);
    assert!(
        text.contains("Its `folders_unknown` then says why"),
        "{text}"
    );
    let plan = Planned {
        folders: vec![("app".into(), "/home/me/Dev/garden-planner/app".into())],
        ..Default::default()
    };
    let done = Summary {
        files: 3,
        bytes: 1_500_000,
        ..Default::default()
    };
    let took = std::time::Duration::from_millis(2140);
    let answer = with_ends(
        pull_result(
            &Job::of_builtin(&cmd),
            &plan,
            &PullEnd::Done(done),
            Default::default(),
            took,
        ),
        Direction::Pull,
        &me,
        &there,
    );
    let shown = &blocks[6];
    assert_eq!(keys(shown), keys(&answer));
    for key in [
        "stdout",
        "stderr",
        "exit_code",
        "pulled",
        "builtin",
        "duration_ms",
    ] {
        assert_eq!(shown[key], answer[key], "{key}");
    }
    for shown in [&blocks[5], &blocks[6]] {
        assert_eq!(
            (&shown["from"], &shown["to"]),
            (&json!(there.name), &json!(me.name))
        );
        assert_eq!(shown["from_id"], shown["computer_id"]);
    }
    // A run's keys, and more.
    let run = keys(&blocks[2]);
    let more: Vec<String> = keys(shown)
        .into_iter()
        .filter(|k| !run.contains(k))
        .collect();
    let own = ["builtin", "from", "from_id", "pulled", "to", "to_id"];
    assert_eq!(more, own);
}

/// The call the text shows is one the API takes.
#[test]
fn the_pull_it_shows_is_a_run_the_api_takes() {
    let text = text();
    let line = text
        .lines()
        .find(|l| l.contains("\"Pull files\", \"project\""));
    let sent = line.unwrap().trim().strip_prefix("-d '").unwrap();
    let body = RunBody::read(sent.strip_suffix('\'').unwrap().as_bytes()).unwrap();
    assert_eq!(body.want.command, "Pull files");
    assert_eq!(body.want.project.as_deref(), Some("garden-planner"));
    assert_eq!(body.timeout.as_secs(), 600);
}
