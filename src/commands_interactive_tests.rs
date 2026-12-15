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
