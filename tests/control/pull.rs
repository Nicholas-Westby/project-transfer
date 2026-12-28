//! Pull files through the control API: a program on a sandbox copies a
//! project's files from the host that lets it, with nobody at the window
//! to look the pull over first.

use crate::api_support::api;
use crate::core_support::wait;
use crate::pull_support::*;
use crate::remote_support::*;
use project_transfer::core::{Action, TransferState};
use project_transfer::model::Direction;
use project_transfer::model::groups::Row;
use project_transfer::transfer::TransferRequest;
use serde_json::{Value, json};

#[test]
fn a_program_pulls_the_files_a_computer_lets_it() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (garden, _) = garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    let (_, list) = api.json("/v1/commands");
    let listed = &list["commands"][0];
    assert_eq!(listed["name"], "Pull files", "{list}");
    assert_eq!(listed["builtin"], "pull_files");
    assert_eq!(
        (&listed["command"], &listed["inputs"]),
        (&json!(""), &json!([]))
    );
    // Where it would write: a folder it makes under `Dev`, which is new.
    let dev = ds.path().join("Dev");
    let made = dev.join("garden").display().to_string();
    let new = json!([{ "name": "garden", "path": made, "new": true }]);
    assert_eq!(
        (&listed["folders"], &listed["projects_folder"]),
        (&new, &json!(dev.display().to_string())),
        "{list}"
    );

    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["exit_code"], 0, "{answer}");
    assert_eq!(answer["builtin"], "pull_files");
    assert_eq!(answer["project"], "garden");
    let pulled = &answer["pulled"];
    assert_eq!(
        (
            &pulled["files"],
            &pulled["removed"],
            &pulled["only_here"],
            &pulled["failed"]
        ),
        (&json!(2), &json!(0), &json!(0), &json!(0)),
        "{answer}"
    );
    let folder = pulled_to(&answer);
    assert_eq!(folder, dev.join("garden"));
    assert_eq!(read(folder.join("data").join("fetched.csv")), "1,2,3");
    // From now on the list says where the next pull writes.
    let (_, list) = api.json("/v1/commands");
    assert_eq!(
        list["commands"][0]["folders"],
        json!([{ "name": "garden", "path": folder.display().to_string() }]),
        "{list}"
    );
    let said_out = answer["stdout"].as_str().unwrap();
    assert!(said_out.starts_with("Pulled 2 files"), "{said_out}");
    assert!(
        said_out.contains(&folder.display().to_string()),
        "{said_out}"
    );
    // Nothing is left open in the window, which says what happened.
    // A copy: the guard would keep `said` from reading the state.
    let s = pair.sandbox.state().clone();
    assert_eq!(s.transfer, TransferState::Idle);
    assert!(s.project(garden).is_some());
    let pulled = "A program on this computer pulled 2 files of `garden` from";
    assert!(said(&pair.sandbox, pulled), "{:#?}", s.activity);
    // The history says the same of the run.
    let id = pair.host.state().project(garden).unwrap().commands[0].id;
    let mut runs = s.history.recent(garden, Row::There(pair.host_id, id));
    let printed: Vec<_> = runs.next().unwrap().output.lines().collect();
    assert_eq!(printed.len(), 1);
    assert!(printed[0].text.starts_with(pulled) && !printed[0].stderr);

    // Again, with nothing new: said as such, and still a success.
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert_eq!(answer["pulled"]["files"], 0);
    let said_out = answer["stdout"].as_str().unwrap();
    assert!(said_out.starts_with("Nothing to pull"), "{said_out}");
}

#[test]
fn a_transfer_open_in_the_window_is_not_pushed_aside() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (garden, _) = garden(&pair, dh.path());
    // The sandbox's user has the pull's preview open.
    pair.sandbox.act(Action::Prepare(TransferRequest {
        peer: pair.host_id,
        project: garden,
        direction: Direction::Pull,
        send_everything: false,
        only_chosen: false,
    }));
    wait(&pair.sandbox, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    let api = api(&pair.sandbox);
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!(status, 409, "{answer}");
    let why = answer["error"].as_str().unwrap();
    assert!(
        why.contains("A transfer is open in the Project Transfer window"),
        "{why}"
    );
    assert!(matches!(
        pair.sandbox.state().transfer,
        TransferState::Ready(_)
    ));
    assert!(!ds.path().join("Dev").join("garden").exists());

    // Once it is closed, the program's pull goes ahead.
    pair.sandbox.act(Action::CancelTransfer);
    pair.sandbox.settle();
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
}

#[test]
fn it_takes_no_inputs_and_ends_when_the_computer_is_unticked() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (garden, _) = garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    let (status, answer) = api.run(json!({ "command": "Pull files", "inputs": { "to": "x" } }));
    assert_eq!(status, 400, "{answer}");
    let why = answer["error"].as_str().unwrap();
    assert!(
        why.contains("`Pull files` has no input named `to`. It takes no inputs."),
        "{why}"
    );

    pair.host.act(Action::LetPullFiles(garden, vec![]));
    pair.host.settle();
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!(status, 404, "{answer}");
    assert!(!ds.path().join("Dev").join("garden").exists());
}

/// The window has one place for a transfer. A program's pull holds it
/// while it goes, its user can end it there, and it is free afterwards.
#[test]
fn it_holds_the_windows_place_and_gives_it_back() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (_, theirs) = garden(&pair, dh.path());
    // Enough files for the pull to still be going when the rest happens.
    for n in 0..600 {
        write(theirs.join(format!("many/{}/{n}.txt", n % 40)), "x");
    }
    let api = api(&pair.sandbox);
    let first = std::thread::scope(|scope| {
        let first = scope.spawn(|| api.run(json!({ "command": "Pull files" })));
        wait(&pair.sandbox, "the pull to take the place", |s| {
            s.by_program.is_some()
        });
        // A second program waits its turn rather than start another.
        let (status, answer) = api.run(json!({ "command": "Pull files" }));
        assert_eq!(status, 409, "{answer}");
        let why = answer["error"].as_str().unwrap();
        assert!(
            why.contains("Another transfer that a program asked for"),
            "{why}"
        );
        // Nor does the window start one over it.
        assert!(pair.sandbox.state().by_program.is_some());
        pair.sandbox.act(Action::CancelTransfer);
        first.join().unwrap()
    });
    // Cancelled while comparing, or part-way through the copy.
    let (status, answer) = first;
    match status {
        409 => {
            let why = answer["error"].as_str().unwrap();
            assert!(
                why.contains("was cancelled in the Project Transfer window"),
                "{why}"
            );
        }
        _ => {
            assert_eq!(
                (status, &answer["exit_code"]),
                (200, &Value::Null),
                "{answer}"
            );
            let why = answer["error"].as_str().unwrap();
            assert!(why.contains("cancelled"), "{why}");
            assert_eq!(answer["timed_out"], false);
        }
    }
    wait(&pair.sandbox, "the place to be free", |s| {
        matches!(s.transfer, TransferState::Idle) && s.by_program.is_none()
    });
    // Asked again, it pulls the rest.
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    let mine = pulled_to(&answer);
    assert_eq!(read(mine.join("many/39/599.txt")), "x");
    let s = pair.sandbox.state();
    assert!(matches!(s.transfer, TransferState::Idle) && s.by_program.is_none());
}

/// Where the host keeps a folder could be anywhere under home, and here
/// nobody reads the path before files land in it.
#[test]
fn a_project_new_here_goes_under_the_projects_folder_whatever_the_host_hints() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let folder = dh.path().join("user/Library/LaunchAgents");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("agent.plist"), "<plist/>").unwrap();
    pair.host.act(Action::CreateProject {
        name: "agents".into(),
        folder,
    });
    pair.host.settle();
    let all = pair.host.state().projects.clone();
    let id = all.iter().find(|p| p.name == "agents").unwrap().id;
    pair.host
        .act(Action::LetPullFiles(id, vec![pair.sandbox_id]));
    pair.host.settle();
    pair.sandbox.act(Action::SelectPeer(pair.host_id));
    let host = pair.host_id;
    wait(&pair.sandbox, "the sandbox to hear of Pull files", |s| {
        let known = s.remote_commands.get(&host);
        known.is_some_and(|all| all.iter().any(|c| c.builtin.is_some()))
    });
    // The sandbox has a folder of its own at that place.
    let mine = ds.path().join("user/Library/LaunchAgents");
    std::fs::create_dir_all(&mine).unwrap();
    let api = api(&pair.sandbox);
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert!(!mine.join("agent.plist").exists(), "{answer}");
    let at = pulled_to(&answer);
    assert!(at.starts_with(ds.path().join("Dev")), "{}", at.display());
    assert_eq!(read(at.join("agent.plist")), "<plist/>");
}

/// A folder the pull leaves out, as it isn't on the host just now, is
/// taken into the project all the same. The host's hint mustn't place it
/// then either, or the next pull would mirror into a folder the host chose.
#[test]
fn a_folder_the_pull_left_out_takes_no_place_from_the_hosts_hint() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (id, _) = garden(&pair, dh.path());
    let theirs = dh.path().join("user/Library/LaunchAgents");
    std::fs::create_dir_all(&theirs).unwrap();
    pair.host.act(Action::AddFolder(id, theirs.clone()));
    pair.host.settle();
    std::fs::remove_dir_all(&theirs).unwrap();
    // The same place on the sandbox holds its user's own files.
    let own = ds.path().join("user/Library/LaunchAgents");
    write(own.join("mine.plist"), "this computer's own agent");

    let api = api(&pair.sandbox);
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    let projects = pair.sandbox.state().projects.clone();
    let garden = projects.iter().find(|p| p.name == "garden").unwrap();
    let placed = garden.folders.iter().filter_map(|f| f.local_path.clone());
    let outside: Vec<_> = placed
        .filter(|at| !at.starts_with(ds.path().join("Dev")))
        .collect();
    assert_eq!(outside, Vec::<std::path::PathBuf>::new(), "{answer}");

    // The host's folder appears, with a file to plant.
    write(theirs.join("agent.plist"), "<plist/>");
    let (status, answer) = api.run(json!({ "command": "Pull files" }));
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert_eq!(read(own.join("mine.plist")), "this computer's own agent");
    assert!(!own.join("agent.plist").exists(), "{answer}");
    let folders = answer["pulled"]["folders"].as_array().unwrap();
    let came = folders
        .iter()
        .map(|f| std::path::PathBuf::from(f["path"].as_str().unwrap()))
        .find(|at| at.join("agent.plist").exists());
    let came = came.unwrap_or_else(|| panic!("the folder didn't come: {answer}"));
    assert!(
        came.starts_with(ds.path().join("Dev")),
        "{}",
        came.display()
    );
}

#[test]
fn gated_file_commands_ask_once_for_each_api_transfer() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (p, folder) = garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    for push in [false, true] {
        let name = if push { "Push files" } else { "Pull files" };
        pair.host.act(Action::ConfigureFiles(
            p,
            push,
            project_transfer::core::FileGrant {
                minimum_s: None,
                computers: vec![pair.sandbox_id],
                gated: true,
                description: "Test files".into(),
            },
        ));
        pair.host.settle();
        let (_, list) = api.json("/v1/commands");
        assert!(
            list["commands"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["name"] == name
                    && c["description"] == "Test files"
                    && c["gated"] == true),
            "{list}"
        );
        if !push {
            assert!(list["commands"][0]["folders"].is_array(), "{list}");
        }
        assert!(pair.host.state().approvals.is_empty());
        for approve in [false, true] {
            std::thread::scope(|scope| {
                let job = scope.spawn(|| api.run(json!({"command":name})));
                wait(&pair.host, "the approval request", |s| {
                    !s.approvals.is_empty()
                });
                let ask = pair.host.state().approvals[0].clone();
                assert_eq!(ask.command.label, name);
                pair.host.act(Action::AnswerRun(ask.id, approve));
                let (status, body) = job.join().unwrap();
                assert_eq!(status == 200, approve, "{status} {body}");
            });
        }
        assert!(folder.join("plan.txt").is_file());
    }
}
