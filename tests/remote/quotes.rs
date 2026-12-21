//! What Windows PowerShell would hand a program in pieces: a computer that
//! runs Windows takes no such value from another one, whatever its script
//! does with it.
#![cfg(windows)]

use crate::core_support::wait;
use crate::remote_support::*;
use project_transfer::command_text::CommandText;
use project_transfer::core::RunStatus;

#[test]
fn a_windows_host_takes_no_value_that_powershell_would_split() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    // Any text, so no type of its own stands in a value's way.
    let say = pair.offered_with(garden, CommandText::new("Say", "\"said $INPUT_MESSAGE\""));

    // Each refusal differs from the one before, so that none is read twice.
    for (value, why) in [
        ("x\\\" --amend \\\"y", "Message can't hold a double quote"),
        ("1.2\\", "Message can't end with a backslash"),
        ("it\"s", "Message can't hold a double quote"),
    ] {
        pair.run(garden, say, &[("INPUT_MESSAGE", value)]);
        let refusal = format!("`Say` did not run: {why}");
        wait(&pair.sandbox, "the host's refusal", |s| {
            s.remote_runs
                .get(&(pair.host_id, say))
                .is_some_and(|r| matches!(&r.status, RunStatus::Failed(t) if t.contains(&refusal)))
        });
        let run = pair.finished(say);
        assert!(run.lines.is_empty(), "{value:?} ran: {run:?}");
    }
    // Nothing ran on the host, and what it says of it holds no value.
    assert!(pair.host.state().command_runs.is_empty());
    assert!(!said(&pair.host, "amend"));

    pair.run(garden, say, &[("INPUT_MESSAGE", "Fix the login page")]);
    wait(&pair.sandbox, "the run that fits to end", |s| {
        s.remote_runs
            .get(&(pair.host_id, say))
            .is_some_and(|r| r.status == RunStatus::Exited(Some(0)))
    });
    let run = pair.finished(say);
    assert_eq!(printed(&run), [(false, "said Fix the login page")]);
}
