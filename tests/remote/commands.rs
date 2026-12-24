//! Remote commands end to end: one computer runs a command another keeps,
//! and reads what it prints, though it may neither push nor pull.
#![cfg(unix)]

use crate::core_support::{ALL, wait};
use crate::remote_support::*;
use project_transfer::core::{Action, RunStatus};

#[test]
fn a_computer_runs_a_command_another_keeps_and_reads_what_it_prints() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let line = "echo \"token for $INPUT_WHO\"; echo careful >&2; pwd -P; exit 3";
    let token = pair.offered(garden, "Token", line);

    // What the sandbox is told of it: enough to choose it, text included.
    let known = pair.sandbox.state().remote_commands[&pair.host_id].clone();
    assert_eq!(known.len(), 1);
    assert_eq!(known[0].label, "Token");
    assert_eq!(known[0].line, line);
    assert_eq!(known[0].description, "What Token is for");
    assert_eq!(known[0].project_name, "garden");
    // And it has no copy of its own to edit or run.
    assert!(pair.sandbox.state().projects.is_empty());

    pair.run(garden, token, &[("INPUT_WHO", "s3cret")]);
    let run = pair.finished(token);
    assert_eq!(run.status, RunStatus::Exited(Some(3)));
    let folder = dh.path().join("src/garden").canonicalize().unwrap();
    let mut lines = printed(&run);
    lines.sort();
    assert_eq!(
        lines,
        [
            (false, folder.to_str().unwrap()),
            (false, "token for s3cret"),
            (true, "careful"),
        ],
        "it ran in the host's folder"
    );

    // The host shows the same run, and says who asked.
    let sandbox = pair.sandbox.state().me.name.clone();
    wait(&pair.host, "the host to show the run", |s| {
        s.command_runs
            .get(&token)
            .is_some_and(|r| r.status == RunStatus::Exited(Some(3)))
    });
    let shown = pair.host.state().command_runs[&token].clone();
    assert_eq!(shown.asked_by.as_deref(), Some(sandbox.as_str()));
    assert_eq!(shown.lines.len(), 3);
    assert!(
        said(&pair.host, &format!("{sandbox} ran `Token` in `garden`")),
        "{:#?}",
        pair.host.state().activity
    );
    // Values can be secrets, so only their names are written down.
    assert!(!said(&pair.host, "s3cret"));
    assert!(!said(&pair.host, "Turned away"));
}

#[test]
fn a_command_is_run_only_for_the_computers_its_user_ticked() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let token = pair.offered(garden, "Token", "echo token");
    let build = command(&pair.host, garden, "Build", "touch built");
    let host = pair.host.state().me.name.clone();

    // One its user never ticked, though the sandbox guessed its id.
    pair.run(garden, build, &[]);
    let run = pair.finished(build);
    let RunStatus::Failed(why) = &run.status else {
        panic!("it ran: {run:?}");
    };
    assert!(
        why.contains(&format!(
            "{host} doesn't run that command for this computer"
        )),
        "{why}"
    );
    assert!(!dh.path().join("src/garden/built").exists());
    assert!(pair.host.state().command_runs.is_empty());
    wait(
        &pair.host,
        "the host to say it turned the sandbox away",
        |s| {
            s.activity.iter().any(|l| {
                l.text
                    .contains("asked to run a command you don't run for it")
            })
        },
    );

    // And one it unticked since.
    pair.host
        .act(Action::AllowRemoteRuns(garden, token, vec![]));
    pair.host.settle();
    pair.run(garden, token, &[]);
    let run = pair.finished(token);
    assert!(matches!(run.status, RunStatus::Failed(_)), "{run:?}");
    assert!(run.lines.is_empty());
}

#[test]
fn stopping_a_run_from_the_asking_computer_ends_the_command() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let serve = pair.offered(garden, "Serve", "echo up; sleep 300; touch survived");
    pair.run(garden, serve, &[]);
    let key = (pair.host_id, garden, serve);
    wait(&pair.sandbox, "the first line", |s| {
        s.remote_runs.get(&key).is_some_and(|r| !r.lines.is_empty())
    });
    pair.sandbox
        .act(Action::StopRemote(pair.host_id, garden, serve));
    let run = pair.finished(serve);
    assert_eq!(run.status, RunStatus::Exited(None));
    // On the host, the command itself is gone, not just the connection.
    wait(&pair.host, "the command to end on the host", |s| {
        s.command_runs
            .get(&serve)
            .is_some_and(|r| r.status == RunStatus::Exited(None))
    });
    assert!(!dh.path().join("src/garden/survived").exists());
}

#[test]
fn the_host_can_stop_a_run_it_does_for_another_computer() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let serve = pair.offered(garden, "Serve", "echo up; sleep 300");
    pair.run(garden, serve, &[]);
    wait(&pair.host, "the run to show on the host", |s| {
        s.command_runs
            .get(&serve)
            .is_some_and(|r| !r.lines.is_empty())
    });
    pair.host.act(Action::StopCommand(serve));
    let run = pair.finished(serve);
    assert_eq!(run.status, RunStatus::Exited(None));
    assert_eq!(printed(&run), [(false, "up")]);
}

#[test]
fn runs_of_one_command_take_turns() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let folder = dh.path().join("src/garden");
    // Two at once would meet in the folder, and the later one say so. Each
    // holds the folder until the test lets it go, so no run ends, and none
    // is given up on, by how fast this machine is.
    let line = "if [ -e busy ]; then echo overlap; else touch busy; \
                while [ ! -f go ]; do sleep 0.1; done; rm go busy; echo alone; fi";
    let once = pair.offered(garden, "Once", line);
    let other = pair.offered(garden, "Other", "echo here");
    // The host's own user started it; the sandbox asks while it runs.
    let hash = project_transfer::commands::command_hash(
        &pair.host.state().project(garden).unwrap().commands[0],
    );
    pair.host
        .act(Action::RunCommand(garden, once, Some(hash), vec![], vec![]));
    wait(&pair.host, "the host's own run to hold the folder", |s| {
        s.command_runs.contains_key(&once) && folder.join("busy").exists()
    });
    pair.run(garden, once, &[]);
    // Until its turn comes the sandbox shows it waiting, not running.
    let key = (pair.host_id, garden, once);
    let mine = |s: &project_transfer::core::UiState| s.remote_runs.get(&key).cloned();
    wait(&pair.sandbox, "the sandbox's run to be asked for", |s| {
        mine(s).is_some()
    });
    // The host says nothing of a run that waits. It has had the time to
    // start this one by now, were it going to: it ran a whole command the
    // sandbox asked for later, whose end has the waiting run look again.
    pair.run(garden, other, &[]);
    assert_eq!(printed(&pair.finished(other)), [(false, "here")]);
    assert!(folder.join("busy").exists(), "the host's run");
    assert!(mine(&pair.sandbox.state()).unwrap().waiting);
    let go = || std::fs::write(folder.join("go"), "").unwrap();
    go();
    wait(&pair.sandbox, "its turn to come", |s| {
        mine(s).is_some_and(|r| !r.waiting && r.status == RunStatus::Running)
    });
    go();
    let run = pair.finished(once);
    assert_eq!(run.status, RunStatus::Exited(Some(0)));
    assert_eq!(printed(&run), [(false, "alone")]);
    assert!(!run.waiting);
}

/// A computer gives values for the inputs a command names. Nothing else
/// in the command's environment is its to set.
#[test]
fn a_value_for_something_the_command_does_not_name_reaches_nothing() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let line = "echo \"who=$INPUT_WHO\"; echo \"path=$PATH\"; env | grep -c -e EVIL -e HIDDEN";
    let show = pair.offered(garden, "Show", line);
    let sent = [
        ("INPUT_WHO", "me"),
        ("PATH", "/evil"),
        ("EVIL", "1"),
        ("INPUT_HIDDEN", "1"),
        ("INPUT_WHO=x EVIL", "1"),
    ];
    pair.run(garden, show, &sent);
    let run = pair.finished(show);
    let lines = printed(&run);
    assert_eq!(lines[0], (false, "who=me"));
    assert!(lines[1].1.starts_with("path=/"), "{lines:?}");
    assert_ne!(lines[1].1, "path=/evil");
    assert_eq!(lines[2], (false, "0"), "something else was set");
}

/// A computer that may push says where a project's folders live on the
/// host. Not the folder the host runs commands in for other computers:
/// there a command would read, and run, what some other folder holds.
#[test]
fn a_computer_that_may_push_cannot_move_the_folder_a_kept_command_runs_in() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    pair.host.act(Action::SetAllows(pair.sandbox_id, ALL));
    let garden = project(&pair.host, dh.path(), "garden");
    let folder = dh.path().join("src/garden");
    std::fs::write(folder.join("notes.txt"), "for the sandbox\n").unwrap();
    let private = dh.path().join("private");
    std::fs::create_dir_all(&private).unwrap();
    std::fs::write(private.join("notes.txt"), "not for the sandbox\n").unwrap();
    let primary = pair.host.state().project(garden).unwrap().primary;
    // Where the host keeps the project's one folder.
    let kept_at = |s: &project_transfer::core::UiState| {
        let p = s.project(garden).unwrap();
        p.folders[0].local_path.clone().unwrap()
    };
    let moves = |to: &std::path::Path| {
        let to = to.display().to_string();
        pair.sandbox
            .act(Action::SetPeerFolderPath(garden, primary, to));
    };

    let show = pair.offered(garden, "Show", "cat notes.txt");
    moves(&private);
    wait(&pair.sandbox, "the host to refuse the move", |s| {
        s.activity
            .iter()
            .any(|l| l.text.contains("Could not change where"))
    });
    let host = pair.host.state().me.name.clone();
    let why = format!(
        "{host} runs commands of `garden` for other computers in `garden`, so only its user \
         can move that folder. Change it on {host}."
    );
    assert!(
        said(&pair.sandbox, &why),
        "{:#?}",
        pair.sandbox.state().activity
    );
    assert_eq!(kept_at(&pair.host.state()), folder);
    pair.run(garden, show, &[]);
    assert_eq!(printed(&pair.finished(show)), [(false, "for the sandbox")]);

    // With no command for another computer to run there, it moves as before.
    pair.host.act(Action::AllowRemoteRuns(garden, show, vec![]));
    pair.host.settle();
    moves(&private);
    wait(&pair.host, "the folder to move", |s| kept_at(s) == private);
}
