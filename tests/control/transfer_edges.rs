//! A program's push at its edges: a project matched by name with nothing
//! to copy, a folder whose place the other computer has already, a push
//! with no folder to send, and the setting that turns programs' transfers
//! off, unticked while one reaches out or writes.

use crate::api_support::{Api, api};
use crate::core_support::{ALL, NONE, start, start_with_api, wait};
use crate::pull_support::*;
use crate::remote_support::*;
use project_transfer::core::{Action, AppCore, TransferState};
use project_transfer::model::{Direction, ProjectId};
use project_transfer::transfer::TransferRequest;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

fn push(api: &Api, project: &str) -> (u16, Value) {
    api.transfer(json!({ "direction": "push", "project": project }))
}

/// The ids `core` has for its projects called `name`.
fn ids_of(core: &AppCore, name: &str) -> Vec<ProjectId> {
    let s = core.state();
    s.projects
        .iter()
        .filter(|p| p.name == name)
        .map(|p| p.id)
        .collect()
}

const ONE: &str = "They are one project now.";

#[test]
fn a_push_that_matches_a_project_by_name_makes_them_one_with_nothing_to_copy() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let theirs = project(&pair.host, dh.path(), "notes");
    project(&pair.sandbox, ds.path(), "notes");
    pair.host.act(Action::SetAllows(pair.sandbox_id, ALL));
    pair.host.settle();
    let api = api(&pair.sandbox);

    let (status, answer) = push(&api, "notes");
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    assert!(out_of(&answer).contains(ONE), "{answer}");
    assert_eq!(ids_of(&pair.sandbox, "notes"), [theirs]);
    let (_, again) = push(&api, "notes");
    assert!(!out_of(&again).contains(ONE), "{again}");
}

/// A folder this computer added to a project both have, whose place the
/// other computer has already, empty: running is what records it there.
#[test]
fn a_folder_new_to_the_other_computer_is_recorded_there_with_nothing_to_copy() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    pair.host.act(Action::SetAllows(pair.sandbox_id, ALL));
    pair.host.settle();
    let notes = project(&pair.sandbox, ds.path(), "notes");
    let api = api(&pair.sandbox);
    let (_, answer) = push(&api, "notes");
    assert_eq!(answer["exit_code"], 0, "{answer}");
    let extra = ds.path().join("extra");
    std::fs::create_dir_all(&extra).unwrap();
    pair.sandbox.act(Action::AddFolder(notes, extra));
    pair.sandbox.settle();

    // Where the window's preview would put it, made there beforehand.
    pair.sandbox.act(Action::Prepare(TransferRequest {
        peer: pair.host_id,
        project: notes,
        direction: Direction::Push,
        send_everything: false,
        only_chosen: false,
    }));
    wait(&pair.sandbox, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    let place = match &pair.sandbox.state().transfer {
        TransferState::Ready(p) => p
            .folders
            .iter()
            .find(|f| f.name == "extra")
            .unwrap()
            .dest_path
            .clone(),
        _ => unreachable!(),
    };
    pair.sandbox.act(Action::DismissTransfer);
    pair.sandbox.settle();
    std::fs::create_dir_all(&place).unwrap();

    let (status, answer) = push(&api, "notes");
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    let s = pair.host.state();
    let theirs = s.projects.iter().find(|p| p.id == notes).unwrap();
    let names: Vec<_> = theirs.folders.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["notes", "extra"], "{answer}");
}

#[test]
fn a_push_with_no_folder_to_send_says_so_and_changes_nothing() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    pair.host.act(Action::SetAllows(pair.sandbox_id, ALL));
    pair.host.settle();
    project(&pair.sandbox, ds.path(), "ghost");
    std::fs::remove_dir_all(ds.path().join("src/ghost")).unwrap();
    let api = api(&pair.sandbox);

    let (status, answer) = push(&api, "ghost");
    assert_eq!((status, &answer["exit_code"]), (200, &json!(1)), "{answer}");
    let out = out_of(&answer);
    let first = format!("Pushed nothing of `ghost` to {}.\n", host_name(&pair));
    assert!(out.starts_with(&first), "{out}");
    assert!(out.contains("Left out folder `ghost`: "), "{out}");
    let err = answer["stderr"].as_str().unwrap();
    let none = "None of the folders of `ghost` could be pushed. The reasons are above.\n";
    assert!(err.contains(none), "{err}");
    assert!(answer.get("error").is_none(), "{answer}");
    assert!(ids_of(&pair.host, "ghost").is_empty(), "{answer}");
}

/// The host, and a sandbox with the API that reaches it through a link
/// that holds each chunk `one_way`.
fn paired_via_link(
    rt: &tokio::runtime::Runtime,
    dh: &Path,
    ds: &Path,
    one_way: Duration,
) -> (Pair, crate::support::delay::Link) {
    let (host, sandbox) = (start(dh), start_with_api(ds));
    let to = format!("127.0.0.1:{}", host.port()).parse().unwrap();
    let link = rt.block_on(crate::support::delay::Link::start(to, one_way));
    let (host_id, sandbox_id) = (host.state().me.id, sandbox.state().me.id);
    sandbox.act(Action::AddByAddress(link.addr.to_string()));
    wait(&sandbox, "the host to be found", |s| {
        s.discovered.iter().any(|d| d.id == host_id)
    });
    let target = {
        let s = sandbox.state();
        s.discovered
            .iter()
            .find(|d| d.id == host_id)
            .unwrap()
            .clone()
    };
    sandbox.act(Action::Pair {
        target,
        requested: ALL,
        offered: NONE,
    });
    wait(&host, "the pairing prompt", |s| s.pair_prompt.is_some());
    host.act(Action::AnswerPair(Some(NONE)));
    sandbox.act(Action::ConfirmPairCode(true));
    wait(&sandbox, "the host to be online", |s| {
        s.peer(host_id).is_some_and(|v| v.online)
    });
    wait(&host, "the host to list the sandbox", |s| {
        s.peer(sandbox_id).is_some()
    });
    host.act(Action::SetAllows(sandbox_id, ALL));
    host.settle();
    let pair = Pair {
        host,
        sandbox,
        host_id,
        sandbox_id,
    };
    (pair, link)
}

const SETTING: &str = "\"Let programs push and pull projects\"";

/// Unticked while the push still reaches the other computer, after the
/// setting was read the first time: the push never starts.
#[test]
fn a_push_asked_for_just_before_the_setting_went_off_never_starts() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (pair, _link) = paired_via_link(&rt, dh.path(), ds.path(), Duration::from_millis(300));
    project(&pair.sandbox, ds.path(), "notes");
    write(ds.path().join("src/notes/plan.txt"), "beds");
    let api = api(&pair.sandbox);

    let (status, answer) = std::thread::scope(|scope| {
        let asked = scope.spawn(|| push(&api, "notes"));
        std::thread::sleep(Duration::from_millis(150));
        pair.sandbox.act(Action::SetControlTransfers(false));
        pair.sandbox.settle();
        asked.join().unwrap()
    });
    assert_eq!(status, 403, "{answer}");
    assert!(
        answer["error"].as_str().unwrap().contains(SETTING),
        "{answer}"
    );
    assert!(ids_of(&pair.host, "notes").is_empty(), "{answer}");
    assert!(pair.sandbox.state().by_program.is_none());
}

/// Unticked while the push writes: it stops, as Cancel in the window
/// would stop it, and says why.
#[test]
fn unticking_the_setting_stops_a_push_under_way() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (pair, _link) = paired_via_link(&rt, dh.path(), ds.path(), Duration::from_millis(40));
    project(&pair.sandbox, ds.path(), "notes");
    for n in 0..600 {
        write(
            ds.path().join(format!("src/notes/many/{}/{n}.txt", n % 40)),
            "x",
        );
    }
    let api = api(&pair.sandbox);

    let (status, answer) = std::thread::scope(|scope| {
        let asked = scope.spawn(|| push(&api, "notes"));
        wait(&pair.sandbox, "the push to write", |s| {
            matches!(s.transfer, TransferState::Running { .. })
        });
        pair.sandbox.act(Action::SetControlTransfers(false));
        asked.join().unwrap()
    });
    assert_eq!(
        (status, &answer["exit_code"]),
        (200, &json!(null)),
        "{answer}"
    );
    let why = answer["error"].as_str().unwrap();
    let start = format!("{SETTING} was turned off in Project Transfer's Settings on this computer");
    assert!(why.starts_with(&start), "{why}");
    let (_, line) = strip(&pair.sandbox).pop().unwrap();
    assert!(line.contains(SETTING), "{line}");
    wait(&pair.sandbox, "the window's place to be free", |s| {
        matches!(s.transfer, TransferState::Idle) && s.by_program.is_none()
    });
}

/// A program's push holds the window's one place for a transfer: another
/// program's and the window's own wait, and Cancel there stops it.
#[test]
fn a_programs_push_holds_the_windows_place_and_cancel_stops_it() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let notes = project(&pair.sandbox, ds.path(), "notes");
    for n in 0..600 {
        write(
            ds.path().join(format!("src/notes/many/{}/{n}.txt", n % 40)),
            "x",
        );
    }
    pair.host.act(Action::SetAllows(pair.sandbox_id, ALL));
    pair.host.settle();
    let api = api(&pair.sandbox);

    let (status, answer) = std::thread::scope(|scope| {
        let first = scope.spawn(|| push(&api, "notes"));
        wait(&pair.sandbox, "the push to take the place", |s| {
            s.by_program.is_some()
        });
        let (status, second) = push(&api, "notes");
        assert_eq!(status, 409, "{second}");
        let why = second["error"].as_str().unwrap();
        assert!(
            why.starts_with("Another transfer that a program asked for"),
            "{why}"
        );
        pair.sandbox.act(Action::Prepare(TransferRequest {
            peer: pair.host_id,
            project: notes,
            direction: Direction::Push,
            send_everything: false,
            only_chosen: false,
        }));
        pair.sandbox.settle();
        assert!(pair.sandbox.state().by_program.is_some());
        pair.sandbox.act(Action::CancelTransfer);
        first.join().unwrap()
    });
    // Cancelled as it compared (409) or as it wrote (200), it says so.
    let why = answer["error"].as_str().unwrap_or_default();
    let said = why.contains("cancelled in the Project Transfer window");
    assert!(said, "{status} {answer}");
    wait(&pair.sandbox, "the place to be free", |s| {
        matches!(s.transfer, TransferState::Idle) && s.by_program.is_none()
    });
    let (status, answer) = push(&api, "notes");
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
}
