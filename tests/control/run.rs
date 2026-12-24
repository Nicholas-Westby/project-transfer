//! The control API end to end: a program on the sandbox lists what the
//! host runs for it, runs one, and reads what it printed, over real HTTP.
#![cfg(unix)]

use crate::api_support::{Api, api};
use crate::core_support::wait;
use crate::remote_support::*;
use crate::run_time::time_to_print;
use project_transfer::command_text::CommandText;
use project_transfer::core::{Action, RunStatus};
use serde_json::{Value, json};
use std::time::Duration;

#[test]
fn a_program_lists_runs_and_reads_a_command_another_computer_keeps() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let line = "echo \"token for $INPUT_WHO\"; echo careful >&2; exit 3";
    let token = pair.offered(garden, "Token", line);
    let api = api(&pair.sandbox);
    let host = pair.host.state().me.name.clone();

    let (status, list) = api.json("/v1/commands");
    assert_eq!(status, 200);
    assert_eq!(
        list,
        json!({
            "commands": [{
                "id": token,
                "name": "Token",
                "description": "What Token is for",
                "command": line,
                "inputs": [{
                    "name": "INPUT_WHO",
                    "label": "Who",
                    "type": "text",
                    "type_name": "Any text",
                    "required": false,
                    "accepts": "Anything at all. It may be empty or have several lines.",
                    "valid": ["Fix the login page", "v2.4 (beta)"],
                    "invalid": [],
                }],
                "computer": host,
                "computer_id": pair.host_id,
                "project": "garden",
                "project_id": garden,
                "runs_on": project_transfer::model::Os::current().name(),
            }],
            "unreachable": [],
        })
    );

    let (status, ran) = api.run(json!({ "command": "Token", "inputs": { "who": "s3cret" } }));
    assert_eq!(status, 200, "{ran}");
    assert_eq!(ran["exit_code"], 3);
    assert_eq!(ran["stdout"], "token for s3cret\n");
    assert_eq!(ran["stderr"], "careful\n");
    assert_eq!(ran["timed_out"], false);
    assert_eq!(ran["truncated"], false);
    assert_eq!(
        (&ran["command"], &ran["computer"]),
        (&json!("Token"), &json!(host))
    );

    // Both computers' users can see that it happened, never with what.
    let took = Duration::from_millis(ran["duration_ms"].as_u64().unwrap());
    let took = project_transfer::units::run_time(took);
    let line = format!("A program on this computer ran `Token` on {host}: exit code 3 in {took}.");
    assert!(
        said(&pair.sandbox, &line),
        "{:#?}",
        pair.sandbox.state().activity
    );
    assert!(!said(&pair.sandbox, "s3cret") && !said(&pair.host, "s3cret"));
    wait(&pair.host, "the host to say who ran it", |s| {
        s.activity
            .iter()
            .any(|l| l.text.contains("ran `Token` in `garden`"))
    });
}

#[test]
fn a_run_that_cannot_be_is_answered_with_why() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    pair.offered(garden, "Token", "echo \"$INPUT_WHO\"");
    let api = api(&pair.sandbox);
    let cases = [
        (json!({ "command": "Publish" }), 404, "named `Publish`"),
        (
            json!({ "command": "Token" }),
            400,
            "needs a value for INPUT_WHO",
        ),
        (
            json!({ "command": "Token", "input": {} }),
            400,
            "unknown field",
        ),
        (json!({}), 400, "missing field `command`"),
    ];
    for (body, status, part) in cases {
        let (got, answer) = api.run(body.clone());
        assert_eq!(got, status, "{body}: {answer}");
        let why = answer["error"].as_str().unwrap();
        assert!(why.contains(part), "{body}: {why}");
    }
    let (status, _) = api.json("/v1/nothing");
    assert_eq!(status, 404);
    let (status, body) = api.get("/v1/run", Some(&api.token));
    assert_eq!(status, 405, "{body}");
    assert!(pair.host.state().command_runs.is_empty(), "nothing ran");
}

#[test]
fn a_run_past_its_time_is_stopped_on_the_other_computer() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let serve = pair.offered(garden, "Serve", "echo up; sleep 300; touch survived");
    let api = api(&pair.sandbox);
    let limit = time_to_print(&pair, &api, garden);
    let (status, ran) = api.run(json!({ "command": "Serve", "timeout_seconds": limit }));
    assert_eq!(status, 200, "{ran}");
    assert_eq!(ran["timed_out"], true);
    let row = project_transfer::model::groups::Row::There(pair.host_id, serve);
    let caller = pair.sandbox.state().history.clone();
    let kept = caller.recent(garden, row).next().unwrap();
    assert_eq!(kept.outcome, project_transfer::core::Outcome::TimedOut);
    let printed: Vec<_> = kept.output.lines().map(|l| l.text.as_str()).collect();
    assert_eq!(printed, ["up"]);
    assert_eq!(ran["exit_code"], Value::Null);
    assert_eq!(ran["stdout"], "up\n", "what it printed until then");
    wait(&pair.host, "the command to end on the host", |s| {
        s.command_runs
            .get(&serve)
            .is_some_and(|r| r.status == RunStatus::Exited(None))
    });
    assert!(!dh.path().join("src/garden/survived").exists());
}

/// Runs of one command take turns, and a program's time runs while it
/// waits for its own. Told it ran, it would take a deploy for done.
#[test]
fn a_run_whose_turn_never_came_is_not_answered_as_one_that_ran() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let serve = pair.offered(garden, "Serve", "echo up >> ran; sleep 300");
    let api = api(&pair.sandbox);
    // The sandbox's own user has it running.
    pair.run(garden, serve, &[]);
    let ran = dh.path().join("src/garden/ran");
    wait(&pair.host, "the first run to start", |_| ran.exists());

    let (status, said) = api.run(json!({ "command": "Serve", "timeout_seconds": 1 }));
    assert_eq!(status, 504, "{said}");
    let host = pair.host.state().me.name.clone();
    assert_eq!(
        said["error"],
        format!(
            "`Serve` hadn't started on {host}, as far as {host} had said, when your 1 second \
             ran out, so the run was called off. It may have been waiting its turn: a \
             command waits while an earlier run of it is under way. Ask again, or allow \
             more time with \"timeout_seconds\"."
        )
    );
    pair.sandbox
        .act(Action::StopRemote(pair.host_id, garden, serve));
    stopped_on_the_host(&pair, serve);
    assert_eq!(std::fs::read_to_string(ran).unwrap(), "up\n", "it ran once");
}

#[test]
fn a_computer_that_does_not_answer_is_named_in_the_list() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    pair.offered(garden, "Token", "echo token");
    let api = api(&pair.sandbox);
    let host = pair.host.state().me.name.clone();
    drop(pair.host);
    let (status, list) = api.json("/v1/commands");
    assert_eq!(status, 200);
    assert_eq!(list["commands"], json!([]));
    assert_eq!(list["unreachable"][0]["computer"], host.as_str());
    assert!(list["unreachable"][0]["reason"].is_string(), "{list}");
    // A run says the same instead of waiting for its time to run out.
    let (status, answer) = api.run(json!({ "command": "Token" }));
    assert_eq!(status, 502, "{answer}");
}

/// Starts `Serve`, which never ends by itself, for a program that holds
/// its connection open, and returns once it runs on the host.
fn waiting_program(pair: &Pair, api: &Api, serve: uuid::Uuid) -> std::net::TcpStream {
    use std::io::Write;
    let at = api.url.strip_prefix("http://").unwrap();
    let mut tcp = std::net::TcpStream::connect(at).unwrap();
    let body = r#"{"command":"Serve"}"#;
    write!(
        tcp,
        "POST /v1/run HTTP/1.1\r\nHost: {at}\r\nAuthorization: Bearer {}\r\n\
         Content-Length: {}\r\n\r\n{body}",
        api.token,
        body.len()
    )
    .unwrap();
    wait(&pair.host, "the command to start", |s| {
        s.command_runs
            .get(&serve)
            .is_some_and(|r| !r.lines.is_empty())
    });
    tcp
}

fn stopped_on_the_host(pair: &Pair, serve: uuid::Uuid) {
    wait(&pair.host, "the command to end on the host", |s| {
        s.command_runs
            .get(&serve)
            .is_some_and(|r| r.status == RunStatus::Exited(None))
    });
}

#[test]
fn a_program_that_hangs_up_stops_the_command_it_started() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let serve = pair.offered(garden, "Serve", "echo up; sleep 300; touch survived");
    let api = api(&pair.sandbox);
    let tcp = waiting_program(&pair, &api, serve);
    drop(tcp);
    stopped_on_the_host(&pair, serve);
    assert!(!dh.path().join("src/garden/survived").exists());
}

#[test]
fn turning_the_api_off_ends_what_programs_are_waiting_for() {
    use std::io::Read;
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let serve = pair.offered(garden, "Serve", "echo up; sleep 300");
    let api = api(&pair.sandbox);
    let mut tcp = waiting_program(&pair, &api, serve);
    pair.sandbox
        .act(project_transfer::core::Action::SetControlApi(false));
    stopped_on_the_host(&pair, serve);
    // The program gets no answer, only the end of its connection.
    tcp.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    let mut answer = Vec::new();
    let _ = tcp.read_to_end(&mut answer);
    assert_eq!(String::from_utf8_lossy(&answer), "");
    assert!(std::net::TcpStream::connect(api.url.strip_prefix("http://").unwrap()).is_err());
}

/// The other computer is reached and nothing is wrong: it is too soon, and
/// the program learns how long to wait as it does for a notification.
#[test]
fn a_run_too_soon_for_its_rate_limit_says_how_long_to_wait() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let mut text = CommandText::new("Limited", "echo ran");
    text.minimum_s = std::num::NonZeroU32::new(600);
    pair.offered_with(garden, text);
    let api = api(&pair.sandbox);
    let (code, body) = api.run(json!({ "command": "Limited" }));
    assert_eq!(code, 200, "{body}");
    let (code, body) = api.run(json!({ "command": "Limited" }));
    assert_eq!(code, 429, "{body}");
    let why = body["error"].as_str().unwrap();
    assert!(
        why.starts_with("`Limited` did not run because of its rate limit."),
        "{why}"
    );
    let wait = body["retry_after_seconds"].as_u64().unwrap();
    assert!((590..=600).contains(&wait), "{body}");
}
