//! What a command printed, as a program gets it from the control API:
//! the text as it was printed, however it travelled between the computers.
#![cfg(unix)]

use crate::api_support::api;
use crate::core_support::wait;
use crate::remote_support::*;
use project_transfer::core::Action;
use serde_json::{Value, json};
use std::time::Duration;

/// What a program gets for running `line` on the host.
fn ran(line: &str) -> Value {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    pair.offered(garden, "Print", line);
    let (status, ran) = api(&pair.sandbox).run(json!({ "command": "Print" }));
    assert_eq!(status, 200, "{ran}");
    ran
}

/// Lines travel in pieces of at most 64 KiB. Minified JSON or base64 is
/// often one line far longer than that.
#[test]
fn a_line_longer_than_a_piece_comes_back_as_one_line() {
    let ran = ran("head -c 150000 /dev/zero | tr '\\0' x; echo; echo done >&2");
    let out = ran["stdout"].as_str().unwrap();
    assert_eq!(out.len(), 150_001);
    assert_eq!(out.matches('\n').count(), 1, "line ends were put into it");
    assert!(out.ends_with("x\n"));
    assert_eq!(ran["stderr"], "done\n");
    assert_eq!(
        (&ran["truncated"], &ran["exit_code"]),
        (&json!(false), &json!(0))
    );
}

#[test]
fn a_character_that_falls_where_a_line_is_cut_survives() {
    // 65,535 x, then a two-byte character across byte 65,536.
    let ran = ran("head -c 65535 /dev/zero | tr '\\0' x; printf '\\303\\251\\n'");
    let out = ran["stdout"].as_str().unwrap();
    assert!(out.ends_with("xé\n"), "{:?}", &out[out.len() - 12..]);
    assert_eq!(out.chars().count(), 65_537);
}

#[test]
fn output_comes_back_as_printed_with_every_line_end_a_line_feed() {
    let ran = ran("printf 'one\\r\\ntwo\\n\\n\\nlast'; printf 'no end' >&2");
    assert_eq!(ran["stdout"], "one\ntwo\n\n\nlast");
    assert_eq!(ran["stderr"], "no end");
}

/// A command that started may have done part of its work. Its program
/// must not be told that the computer couldn't be reached, which reads as
/// nothing having run and invites running it again.
#[test]
fn a_run_lost_after_it_started_still_says_what_it_printed() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let slow = pair.offered(garden, "Slow", "echo started; sleep 300");
    let api = api(&pair.sandbox);
    let calling = std::thread::spawn(move || api.run(json!({ "command": "Slow" })));
    wait(&pair.host, "the command to print", |s| {
        let run = s.command_runs.get(&slow);
        run.is_some_and(|r| !r.lines.is_empty())
    });
    // Time for the line to reach the sandbox.
    std::thread::sleep(Duration::from_millis(500));
    pair.sandbox.act(Action::Unpair(pair.host_id));

    let (status, said) = calling.join().unwrap();
    assert_eq!(status, 200, "{said}");
    assert_eq!(said["stdout"], "started\n");
    assert_eq!(
        (&said["exit_code"], &said["timed_out"]),
        (&Value::Null, &json!(false))
    );
    let why = said["error"].as_str().expect("why it was lost");
    assert!(why.contains("no longer paired"), "{why}");
}

#[test]
fn each_program_run_gets_fresh_output_in_both_windows_and_can_be_stopped() {
    use project_transfer::core::RunStatus;
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let p = project(&pair.host, dh.path(), "garden");
    let c = pair.offered(p, "Listen", "echo started; sleep 300");
    let api = api(&pair.sandbox);
    let key = (pair.host_id, p, c);
    let mut previous = None;
    for _ in 0..2 {
        std::thread::scope(|scope| {
            let job = scope.spawn(|| api.run(json!({"command":c})));
            wait(&pair.sandbox, "visible output from the API request", |s| {
                s.remote_runs
                    .get(&key)
                    .is_some_and(|r| r.status == RunStatus::Running && !r.lines.is_empty())
            });
            let here = pair.sandbox.state().remote_runs[&key].clone();
            let there = pair.host.state().command_runs[&c].clone();
            assert_eq!(printed(&here), [(false, "started")]);
            assert_ne!(previous, Some((here.id, there.id)));
            previous = Some((here.id, there.id));
            pair.sandbox.act(Action::StopRemote(key.0, p, c));
            let (code, body) = job.join().unwrap();
            assert_eq!(code, 200, "{body}");
            assert!(body["exit_code"].is_null());
            assert_eq!(pair.finished(c).status, RunStatus::Exited(None));
            wait(&pair.host, "the host process to stop", |s| {
                s.command_runs[&c].status == RunStatus::Exited(None)
            });
        });
    }
}
