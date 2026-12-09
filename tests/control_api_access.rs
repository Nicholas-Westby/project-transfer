//! Who the control API answers, end to end: the help for anyone on this
//! computer, the rest only for a program that read the token.
#![cfg(unix)]

mod api_support;
mod core_support;
mod remote_support;

use api_support::{agent, api};
use core_support::wait;
use remote_support::*;

#[test]
fn only_a_program_with_the_token_gets_past_the_help() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let api = api(&pair.sandbox);

    // The help needs none, and says where the token is without giving it.
    for path in ["/v1/help", "/"] {
        let (status, help) = api.get(path, None);
        assert_eq!(status, 200, "{path}");
        assert!(help.starts_with("# Project Transfer control API"), "{help}");
        assert!(help.contains(&api.url), "{help}");
        assert!(help.contains(api.file.to_str().unwrap()), "{help}");
        assert!(!help.contains(&api.token), "the help gives the token away");
    }
    for token in [None, Some("wrong"), Some("")] {
        let (status, body) = api.get("/v1/commands", token);
        assert_eq!(status, 401, "{token:?}: {body}");
        assert!(body.contains("Authorization: Bearer"), "{body}");
        // Where to read it, since the last one a program read may be old.
        assert!(body.contains(api.file.to_str().unwrap()), "{body}");
    }
    let mut unasked = agent()
        .post(format!("{}/v1/run", api.url))
        .send("{}")
        .unwrap();
    assert_eq!(unasked.status().as_u16(), 401);
    let _ = unasked.body_mut().read_to_string();
    wait(
        &pair.sandbox,
        "the sandbox to say it turned a program away",
        |s| {
            s.activity
                .iter()
                .any(|l| l.text.contains("control API without its token"))
        },
    );
}

/// Requests the usual clients don't send, which a program that speaks
/// HTTP by hand may.
#[test]
fn a_request_out_of_the_ordinary_is_answered_as_what_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let core = core_support::start_with_api(dir.path());
    let api = api(&core);
    // HEAD is GET without the body.
    let head = api.raw("HEAD /v1/help HTTP/1.1\r\nHost: {host}\r\n\r\n");
    let (headers, body) = head.split_once("\r\n\r\n").unwrap();
    assert!(headers.starts_with("HTTP/1.1 200 OK\r\n"), "{head}");
    assert_eq!(body, "", "{head}");
    // Lines that end in a line feed alone, as typed into `nc`.
    let typed = api.raw("GET /v1/help HTTP/1.1\nHost: {host}\n\n");
    assert!(typed.starts_with("HTTP/1.1 200 OK\r\n"), "{typed}");
    assert!(typed.contains("# Project Transfer control API"), "{typed}");
    // A run whose body has no length would be read as a run of nothing.
    let unsized_run = "POST /v1/run HTTP/1.1\r\nHost: {host}\r\n\
                       Authorization: Bearer {token}\r\n\r\n{\"command\":\"Token\"}";
    let answer = api.raw(unsized_run);
    assert!(answer.starts_with("HTTP/1.1 411 "), "{answer}");
    assert!(answer.contains("Content-Length"), "{answer}");
    let unmeant = api.raw("HEAD /v1/run HTTP/1.1\r\nHost: {host}\r\n\r\n");
    assert!(unmeant.starts_with("HTTP/1.1 401 "), "{unmeant}");
    assert!(unmeant.ends_with("\r\n\r\n"), "{unmeant}");
}

/// The help's own lines, as written, in the plainest shell there is and
/// with a data home whose path a shell could trip over.
#[test]
fn the_helps_shell_lines_read_the_address_and_the_token_from_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let core = core_support::start_with_api(&dir.path().join("it's $HOME here"));
    let api = api(&core);
    let (_, help) = api.get("/v1/help", None);
    let lines: Vec<&str> = help
        .lines()
        .map(str::trim_start)
        .filter(|l| ["FILE=", "URL=", "TOKEN="].iter().any(|k| l.starts_with(k)))
        .collect();
    assert_eq!(lines.len(), 3, "{help}");
    let script = format!("{}\nprintf '%s %s' \"$URL\" \"$TOKEN\"", lines.join("\n"));
    let ran = std::process::Command::new("sh")
        .args(["-c", &script])
        .output()
        .unwrap();
    assert!(ran.status.success(), "{ran:?}");
    let read = String::from_utf8(ran.stdout).unwrap();
    assert_eq!(read, format!("{} {}", api.url, api.token));
}
