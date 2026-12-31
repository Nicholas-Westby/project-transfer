//! Environment over the control API and between two computers: what it
//! tells, who may run it, and that it runs as any other command does.

use crate::api_support::api;
use crate::core_support::wait;
use crate::proposal_support::*;
use crate::remote_support::*;
use project_transfer::core::{Action, FileGrant, RunStatus};
use project_transfer::model::{CommandId, InstanceId, ProjectId};
use project_transfer::proposals::{Decision, Revision, shown};
use project_transfer::remote_commands::{self, ENVIRONMENT_DESCRIPTION, ENVIRONMENT_LINE};
use serde_json::{Value, json};
use std::num::NonZeroU32;
use std::process::Command;
use std::time::{Duration, Instant};

/// Gives `garden` on the host its Environment, for the sandbox.
fn environment(pair: &Pair, garden: ProjectId, grant: FileGrant) -> CommandId {
    pair.host.act(Action::ConfigureEnvironment(garden, grant));
    pair.host.settle();
    pair.host.state().project(garden).unwrap().commands[0].id
}

fn open_to(computer: InstanceId) -> FileGrant {
    FileGrant {
        computers: vec![computer],
        ..Default::default()
    }
}

/// The one that any build of this repository needs is there wherever its
/// tests run.
fn tells_of_this_computer(text: &str) {
    let version = env!("CARGO_PKG_VERSION");
    for part in [
        format!("  Project Transfer: {version}\n"),
        "\n  OS: ".into(),
        "\nShells\n  Commands run in: ".into(),
        "\nVolumes\n  ".into(),
        "\n  Cargo: ".into(),
    ] {
        assert!(text.contains(&part), "no {part:?} in {text}");
    }
}

#[test]
fn a_program_reads_another_computers_environment() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let id = environment(&pair, garden, open_to(pair.sandbox_id));
    let api = api(&pair.sandbox);
    let (_, list) = api.json("/v1/commands");
    let entry = &list["commands"][0];
    assert_eq!(entry["builtin"], "environment", "{list}");
    assert_eq!(entry["command"], ENVIRONMENT_LINE);
    assert_eq!(entry["description"], ENVIRONMENT_DESCRIPTION);
    let (status, ran) = api.run(json!({"command": id, "timeout_seconds": 60}));
    assert_eq!(status, 200, "{ran}");
    assert_eq!(ran["exit_code"], 0, "{ran}");
    let said = ran["stdout"].as_str().unwrap();
    tells_of_this_computer(said);
    // Which volume the project is on, and not where.
    assert!(said.contains(", holds the current folder"), "{said}");
    let folder = dh.path().display().to_string();
    assert!(!said.contains(&folder), "{said}");

    // Not a transfer: turning those off for programs leaves it.
    pair.sandbox.act(Action::SetControlTransfers(false));
    pair.sandbox.settle();
    assert_eq!(api.run(json!({"command": id})).0, 200);
}

/// The one who keeps it runs it too, also with the project's folder gone,
/// which only a command that works in it needs.
#[test]
fn it_runs_here_and_without_the_projects_folder() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let id = environment(&pair, garden, FileGrant::default());
    let runs = || {
        let run = Action::RunCommand(garden, id, None, Vec::new(), Vec::new());
        pair.host.act(run);
        pair.host.settle();
        wait(&pair.host, "the report", |s| {
            let run = s.command_runs.get(&id);
            run.is_some_and(|r| r.status != RunStatus::Running)
        });
        let run = pair.host.state().command_runs[&id].clone();
        let text: Vec<&str> = run.lines.iter().map(|l| l.text.as_str()).collect();
        tells_of_this_computer(&format!("{}\n", text.join("\n")));
    };
    runs();
    std::fs::remove_dir_all(dh.path().join("src/garden")).unwrap();
    runs();
    // Nobody was ticked for it.
    let api = api(&pair.sandbox);
    assert_eq!(api.json("/v1/commands").1["commands"], json!([]));
    assert_eq!(api.run(json!({"command": id})).0, 404);
}

/// A version manager's stand-in starts the tool itself, and one that hangs
/// went on after it: it held the report's output open, so a run never ended.
#[test]
fn a_tool_that_hangs_holds_nothing_up_and_does_not_stay() {
    let dir = tempfile::tempdir().unwrap();
    let held = dir.path().join("held");
    let (file, hangs) = match cfg!(windows) {
        // The file is open for as long as the program that writes it runs.
        true => ("yarn.cmd", "@ping -n 90 127.0.0.1 > \"%~dp0held\"\r\n"),
        false => (
            "yarn",
            "#!/bin/sh\nsleep 90 &\necho $! > \"${0%/*}/held\"\nwait\n",
        ),
    };
    let file = dir.path().join(file);
    std::fs::write(&file, hangs).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let folders = [dir.path().to_owned()]
        .into_iter()
        .chain(std::env::split_paths(&path));
    let began = Instant::now();
    let ran = Command::new(env!("CARGO_BIN_EXE_project-transfer"))
        .arg("environment")
        .env("PATH", std::env::join_paths(folders).unwrap())
        .output()
        .unwrap();
    assert!(began.elapsed().as_secs() < 45, "{:?}", began.elapsed());
    let said = String::from_utf8_lossy(&ran.stdout);
    assert!(ran.status.success(), "{ran:?}");
    let yarn = "  Yarn: there, but it did not answer in time\n";
    assert!(said.contains(yarn), "{said}");
    tells_of_this_computer(&said);

    let ended = || {
        if cfg!(windows) {
            return std::fs::remove_file(&held).is_ok();
        }
        let id = std::fs::read_to_string(&held).unwrap();
        let mut ps = Command::new("ps");
        let asked = ps.args(["-o", "stat=", "-p", id.trim()]).output();
        let state = asked.unwrap().stdout;
        // One that nobody asked how it ended is still listed, as a zombie.
        state.is_empty() || state.starts_with(b"Z")
    };
    while !ended() {
        assert!(began.elapsed().as_secs() < 60, "it still runs");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Its approval and its rate limit hold as they do for a script.
#[test]
fn each_run_waits_for_approval_and_for_the_rate_limit() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let grant = FileGrant {
        gated: true,
        minimum_s: NonZeroU32::new(600),
        description: "Read it before you build here".into(),
        ..open_to(pair.sandbox_id)
    };
    let id = environment(&pair, garden, grant);
    let api = api(&pair.sandbox);
    let entry = api.json("/v1/commands").1["commands"][0].clone();
    assert_eq!(entry["gated"], true);
    assert_eq!(entry["description"], "Read it before you build here");
    for allow in [false, true] {
        std::thread::scope(|scope| {
            let job = scope.spawn(|| api.run(json!({"command": id})));
            wait(&pair.host, "a run to approve", |s| !s.approvals.is_empty());
            let ask = pair.host.state().approvals[0].id;
            pair.host.act(Action::AnswerRun(ask, allow));
            assert_eq!(job.join().unwrap().0 == 200, allow);
        });
    }
    let (status, again) = api.run(json!({"command": id}));
    assert_eq!(status, 429, "{again}");
    assert!(pair.host.state().approvals.is_empty());
}

fn asks() -> Value {
    json!({"items": [{
        "project": "garden",
        "environment": true,
        "reason": "So I build for the Rust version there.",
        "require_approval": true,
        "rate_limit_seconds": 60,
    }]})
}

#[test]
fn it_can_be_proposed_with_its_options() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let api = api(&pair.sandbox);
    let id = proposed(&api, asks());
    let r = waiting(&pair.host);
    decide(&pair.host, &r, &[0], "");
    let c = pair.host.state().project(garden).unwrap().commands[0].clone();
    assert!(remote_commands::runs_app(&c) && remote_commands::gated(&c));
    assert_eq!(c.minimum_s, NonZeroU32::new(60));
    assert_eq!(c.remote.unwrap().computers, [pair.sandbox_id]);
    let answer = asked(&api, &id);
    assert_eq!(answer["items"][0]["kind"], "environment", "{answer}");
    assert_eq!(answer["items"][0]["state"], "accepted", "{answer}");

    // One is enough for a project.
    let (status, again) = propose(&api, asks());
    assert_eq!(status, 400, "{again}");
    let said = again.to_string();
    assert!(said.contains("`garden` has Environment on"), "{said}");
    // And no text of it is anybody's to change.
    let change = json!({"items": [{
        "project": "garden", "change": "Environment", "command": "echo x", "reason": "Shorter.",
    }]});
    assert_ne!(propose(&api, change).0, 202);
}

#[test]
fn its_user_revises_how_it_runs_and_nothing_else() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let api = api(&pair.sandbox);
    proposed(&api, asks());
    let r = waiting(&pair.host);
    let base = shown(&r, 0, &pair.host.state().projects, &[]).unwrap();
    let mut mine = Revision::new(&base, &r.items[0].options, false);
    assert!(mine.gated && mine.remote);
    mine.gated = false;
    mine.text.minimum_s = None;
    send(
        &pair.host,
        &r,
        vec![(0, Decision::Revise(Box::new(mine)))],
        "",
    );
    let c = pair.host.state().project(garden).unwrap().commands[0].clone();
    assert!(!remote_commands::gated(&c) && c.minimum_s.is_none());
}
