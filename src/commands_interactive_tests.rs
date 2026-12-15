use super::*;
use crate::commands::{run_with_input, tests::collect};
use std::sync::mpsc;
use std::time::Duration;

#[test]
fn a_prompt_is_visible_before_the_command_has_a_reply() {
    #[cfg(unix)]
    let script = "test -t 0 || exit 3; printf 'Subscription? ' >/dev/tty; read -r choice; test \"$choice\" = 'second option' || exit 4; echo done";
    #[cfg(windows)]
    let script = "[Console]::Write('Subscription? '); if ([Console]::ReadLine() -ne 'second option') {exit 4}; echo done";
    let dir = tempfile::tempdir().unwrap();
    let (out, rx) = mpsc::channel();
    let running = run_with_input(script, dir.path(), &[], out, true).unwrap();
    let mut lines = vec![];
    let mut prompt = String::new();
    loop {
        let event = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        if let CommandOutput::Line {
            text, open: true, ..
        } = &event
        {
            prompt.push_str(text);
            if prompt.ends_with("Subscription? ") {
                break;
            }
        }
        if matches!(event, CommandOutput::Exited(_)) {
            panic!("missing prompt: {lines:?}, {event:?}");
        }
        lines.push(event);
    }
    let input = running.input.as_ref().unwrap();
    assert!(input.send(Some("one\ntwo".into())).is_err());
    input.send(Some("second option".into())).unwrap();
    let got = collect(&rx, 5);
    running.stop();
    assert_eq!(got.last(), Some(&CommandOutput::Exited(Some(0))), "{got:?}");
    assert!(!format!("{got:?}").contains("second option"));
}

#[test]
fn an_empty_reply_and_end_of_input_are_different() {
    let (out, rx) = mpsc::channel();
    let dir = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    let script = "read -r x && test -z \"$x\" && ! read -r y";
    #[cfg(windows)]
    let script = "if ('' -cne [Console]::ReadLine()) {exit 3}; if ($null -ne [Console]::ReadLine()) {exit 4}";
    let running = run_with_input(script, dir.path(), &[], out, true).unwrap();
    let input = running.input.as_ref().unwrap();
    input.send(Some(String::new())).unwrap();
    input.send(None).unwrap();
    let got = collect(&rx, 5);
    running.stop();
    assert_eq!(got.last(), Some(&CommandOutput::Exited(Some(0))), "{got:?}");
}

#[cfg(windows)]
#[test]
fn read_host_prompts_without_echo_for_plain_and_secure_values() {
    let dir = tempfile::tempdir().unwrap();
    let script = r#"
$n = Read-Host 'Größe wählen'
if ($n -ne 'größer') {exit 3}
$secret = Read-Host -AsSecureString -Prompt 'Password'
if ($secret -isnot [Security.SecureString] -or $secret.Length -ne 6) {exit 4}
Write-Output 'done'
"#;
    let (out, rx) = mpsc::channel();
    let running = run_with_input(script, dir.path(), &[], out, true).unwrap();
    let input = running.input.as_ref().unwrap();
    let mut printed = String::new();
    for (prompt, reply) in [("Größe wählen: ", "größer"), ("Password: ", "tésté1")] {
        while !printed.ends_with(prompt) {
            match rx.recv_timeout(Duration::from_secs(10)).unwrap() {
                CommandOutput::Line { text, .. } => printed.push_str(&text),
                event => panic!("missing prompt after {printed:?}: {event:?}"),
            }
        }
        input.send(Some(reply.into())).unwrap();
    }
    let got = collect(&rx, 10);
    running.stop();
    assert_eq!(got.last(), Some(&CommandOutput::Exited(Some(0))), "{got:?}");
    printed.push_str(&format!("{got:?}"));
    assert!(
        !printed.contains("größer") && !printed.contains("tésté1"),
        "{printed}"
    );
}

#[cfg(windows)]
#[test]
fn the_local_script_keeps_its_header_variables_and_exit_code() {
    let dir = tempfile::tempdir().unwrap();
    let script = r#"using namespace System.Text
param([string] $label = 'tool')
if ($env:PROJECT_TRANSFER_SCRIPT -or $label -cne 'tool') {exit 2}
if ($INPUT_NAME -cne 'example' -or [Encoding]::UTF8.WebName -ne 'utf-8') {exit 3}
exit 17
"#;
    let (out, rx) = mpsc::channel();
    let env = [("INPUT_NAME".into(), "example".into())];
    let running = run_with_input(script, dir.path(), &env, out, true).unwrap();
    let got = collect(&rx, 10);
    running.stop();
    assert_eq!(got, vec![CommandOutput::Exited(Some(17))]);
}

#[cfg(windows)]
#[test]
fn native_output_and_error_text_use_utf8_for_local_and_remote_runs() {
    let script = "using namespace System.Text\n[Console]::Error.WriteLine('Fehler: größer')\ncmd /d /c echo Kind: größer";
    let dir = tempfile::tempdir().unwrap();
    for local in [true, false] {
        let (out, rx) = mpsc::channel();
        let running = run_with_input(script, dir.path(), &[], out, local).unwrap();
        assert_eq!(running.input.is_some(), local);
        let got = collect(&rx, 10);
        running.stop();
        assert_eq!(got.last(), Some(&CommandOutput::Exited(Some(0))), "{got:?}");
        let mut stdout = String::new();
        let mut stderr = String::new();
        for event in got {
            if let CommandOutput::Line {
                stderr: error,
                text,
                ..
            } = event
            {
                if error {
                    stderr.push_str(&text);
                } else {
                    stdout.push_str(&text);
                }
            }
        }
        assert_eq!(stderr, "Fehler: größer");
        assert_eq!(stdout, "Kind: größer");
    }
}
