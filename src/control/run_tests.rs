use super::*;
use serde_json::json;

fn why(reply: Reply) -> (u16, String) {
    let body: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
    (reply.status, body["error"].as_str().unwrap().to_string())
}

#[test]
fn a_run_is_asked_for_by_name_with_the_rest_left_out() {
    let ask = RunBody::read(br#"{"command": "Token"}"#).unwrap();
    assert_eq!(ask.want.command, "Token");
    assert_eq!((ask.want.computer, ask.want.project), (None, None));
    assert!(ask.inputs.is_empty());
    assert_eq!(ask.timeout, Duration::from_secs(600));
}

#[test]
fn a_run_can_say_where_with_what_and_for_how_long() {
    let body = json!({
        "command": "Deploy", "computer": "Host", "project": "tides",
        "inputs": { "INPUT_ENV": "staging" }, "timeout_seconds": 5,
    });
    let ask = RunBody::read(body.to_string().as_bytes()).unwrap();
    assert_eq!(ask.want.computer.as_deref(), Some("Host"));
    assert_eq!(ask.want.project.as_deref(), Some("tides"));
    assert_eq!(ask.inputs["INPUT_ENV"], "staging");
    assert_eq!(ask.timeout, Duration::from_secs(5));
}

#[test]
fn a_body_that_is_not_what_a_run_takes_says_what_is_wrong() {
    let cases = [
        ("", "isn't JSON"),
        ("[1]", "isn't JSON"),
        (r#"{"inputs": {}}"#, "missing field `command`"),
        (
            r#"{"command": "x", "timeout": 3}"#,
            "unknown field `timeout`",
        ),
        (r#"{"command": "x", "timeout_seconds": 0}"#, "1 to 3600"),
        (r#"{"command": "x", "timeout_seconds": 3601}"#, "1 to 3600"),
        (r#"{"command": " "}"#, "which command"),
    ];
    for (body, part) in cases {
        let (status, said) = why(RunBody::read(body.as_bytes()).unwrap_err());
        assert_eq!(status, 400, "{body}");
        assert!(said.contains(part), "{body}: {said}");
    }
}

fn line(stderr: bool, text: &str) -> Printed {
    piece(stderr, text, false)
}

fn piece(stderr: bool, text: &str, open: bool) -> Printed {
    Printed {
        stderr,
        text: text.into(),
        open,
    }
}

/// A program gets the output as it was printed, not as it travelled: a
/// long line in one piece again, and no line end where none was printed.
#[test]
fn pieces_of_one_line_are_put_together_and_no_line_end_is_added() {
    let mut out = Collected::with_room(1024);
    out.push(piece(false, "aaa", true));
    out.push(line(true, "careful"));
    out.push(piece(false, "bbb", false));
    out.push(piece(false, "last", true));
    out.push(piece(true, "no end", true));
    assert_eq!(
        (out.stdout.as_str(), out.stderr.as_str()),
        ("aaabbb\nlast", "careful\nno end")
    );
    // A piece takes the room of its text, and a line end one more.
    let mut out = Collected::with_room(7);
    out.push(piece(false, "abc", true));
    out.push(piece(false, "def", false));
    assert_eq!(out.stdout, "abcdef\n");
    assert!(!out.truncated);
}

#[test]
fn what_a_command_prints_is_kept_apart_by_where_it_printed_it() {
    let mut out = Collected::with_room(1024);
    out.push(line(false, "one"));
    out.push(line(true, "careful"));
    out.push(line(false, "two"));
    assert_eq!(
        (out.stdout.as_str(), out.stderr.as_str()),
        ("one\ntwo\n", "careful\n")
    );
    assert!(!out.truncated);
}

#[test]
fn output_past_the_room_for_it_is_dropped_and_said_to_be() {
    let mut out = Collected::with_room(10);
    out.push(line(false, "12345"));
    out.push(line(true, "abc"));
    // Would end past the room: dropped whole, with all that follows.
    out.push(line(false, "x"));
    out.push(line(false, ""));
    assert_eq!(
        (out.stdout.as_str(), out.stderr.as_str()),
        ("12345\n", "abc\n")
    );
    assert!(out.truncated);
}

fn token_on_host() -> crate::control::commands::Offered {
    crate::control::commands::Offered {
        computer: uuid::Uuid::from_u128(1),
        computer_name: "Host".into(),
        command: crate::protocol::RemoteCommand {
            gated: false,
            project: uuid::Uuid::from_u128(10),
            project_name: "garden".into(),
            id: uuid::Uuid::from_u128(100),
            label: "Token".into(),
            line: "gh auth token".into(),
            description: String::new(),
            input_types: Vec::new(),
            os: crate::model::Os::MacOs,
            builtin: None,
            chain: None,
        },
    }
}

#[test]
fn a_run_is_known_to_have_started_once_it_says_so_or_prints() {
    let mut out = Collected::with_room(1024);
    assert_eq!(out.reached, Reached::Nothing);
    out.told(RunEvent::Asked);
    assert_eq!(out.reached, Reached::Asked);
    out.told(RunEvent::Started);
    assert_eq!(out.reached, Reached::Started);
    let mut out = Collected::with_room(1024);
    out.told(RunEvent::Printed(line(false, "one")));
    assert_eq!(
        (out.reached, out.stdout.as_str()),
        (Reached::Started, "one\n")
    );
}

/// Neither is a run cut short, and why differs. Only the first is sure
/// that nothing ran: word that a command started can be on its way when
/// the time runs out.
#[test]
fn a_run_out_of_time_before_it_started_says_what_it_waited_for() {
    let cmd = token_on_host();
    let (status, said) = why(never_started(
        &cmd,
        Reached::Nothing,
        Duration::from_secs(1),
    ));
    assert_eq!(status, 504);
    assert_eq!(
        said,
        "Host hadn't answered when your 1 second ran out, so `Token` never ran. Check that \
         Host is on with Project Transfer open, or allow more time with \"timeout_seconds\"."
    );
    let (status, said) = why(never_started(&cmd, Reached::Asked, Duration::from_secs(30)));
    assert_eq!(status, 504);
    assert_eq!(
        said,
        "`Token` hadn't started on Host, as far as Host had said, when your 30 seconds ran \
         out, so the run was called off. It may have been waiting its turn: a command waits \
         while an earlier run of it is under way. Ask again, or allow more time with \
         \"timeout_seconds\"."
    );
}

#[test]
fn a_run_out_of_time_before_its_command_was_found_says_how_to_be_quicker() {
    let want = Want {
        command: " Token ".into(),
        computer: None,
        project: None,
    };
    let (status, said) = why(unfound_in_time(&want, Duration::from_secs(1)));
    assert_eq!(status, 504);
    assert_eq!(
        said,
        "The paired computers hadn't all said what they run when your 1 second ran out, so \
         `Token` never ran. Give the command's id or name its computer with \"computer\", \
         which asks that computer alone, or allow more time with \"timeout_seconds\"."
    );
    // One that named a computer already is not told to name it.
    let want = Want {
        computer: Some("Host".into()),
        ..want
    };
    let (status, said) = why(unfound_in_time(&want, Duration::from_secs(2)));
    assert_eq!(status, 504);
    assert_eq!(
        said,
        "This computer hadn't heard of the command `Token` names, so it asked every paired \
         computer what they run, and they hadn't all answered when your 2 seconds ran out. \
         Nothing ran. Check the id or the names against GET /v1/commands, or allow more \
         time with \"timeout_seconds\"."
    );
}

#[test]
fn the_answer_to_a_run_says_how_it_went() {
    let mut out = Collected::with_room(1024);
    out.push(line(false, "token"));
    let cmd = token_on_host();
    let ended = Ended::Exited(Some(3));
    let took = Duration::from_millis(412);
    assert_eq!(
        result(&cmd, &out, &ended, took),
        json!({
            "command": "Token",
            "command_id": uuid::Uuid::from_u128(100),
            "computer": "Host",
            "computer_id": uuid::Uuid::from_u128(1),
            "project": "garden",
            "project_id": uuid::Uuid::from_u128(10),
            "exit_code": 3,
            "stdout": "token\n",
            "stderr": "",
            "timed_out": false,
            "truncated": false,
            "duration_ms": 412,
        })
    );
    let stopped = result(&cmd, &out, &Ended::Exited(None), took);
    assert_eq!(stopped["exit_code"], serde_json::Value::Null);
    assert_eq!(stopped["timed_out"], false);
    let late = result(&cmd, &out, &Ended::TimedOut, took);
    assert_eq!(late["exit_code"], serde_json::Value::Null);
    assert_eq!(late["timed_out"], true);
    assert_eq!(late["stdout"], "token\n", "what it printed until then");
    assert_eq!(late.get("error"), None, "an error only when one happened");
    let lost = result(&cmd, &out, &Ended::Lost("Host hung up.".into()), took);
    assert_eq!(lost["error"], "Host hung up.");
    assert_eq!(
        (&lost["exit_code"], &lost["timed_out"], &lost["stdout"]),
        (&serde_json::Value::Null, &json!(false), &json!("token\n"))
    );
}

#[test]
fn a_configured_default_applies_only_to_runs_without_an_explicit_limit() {
    let read = |body| {
        RunBody::with_timeout(body, 7.try_into().unwrap())
            .unwrap()
            .timeout
    };
    assert_eq!(read(br#"{"command":"Build"}"#).as_secs(), 420);
    assert_eq!(
        read(br#"{"command":"Build","timeout_seconds":15}"#).as_secs(),
        15
    );
    assert_eq!(timeout_of(None).unwrap().as_secs(), 120);
}
