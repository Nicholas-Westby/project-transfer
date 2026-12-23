//! The app's own program, started the way a coding agent starts it by
//! mistake for the library's tests. Only where a home that is a plain file
//! keeps the app from opening anything: were the check gone, the program
//! would fail there too, and never put a window on the screen.
#![cfg(unix)]

use std::process::{Command, Output};

/// Runs the program as an agent would, with no place it could open.
fn started(by_agent: bool, with_home: bool) -> (Output, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a file");
    std::fs::write(&file, "").unwrap();
    let mut program = Command::new(env!("CARGO_BIN_EXE_project-transfer"));
    program.env("HOME", &file).env("XDG_DATA_HOME", &file);
    program.env_remove("PROJECT_TRANSFER_HOME");
    // Whatever runs the tests may be an agent itself.
    for agent in ["AI_AGENT", "CLAUDECODE", "CODEX_SANDBOX", "CODEX_THREAD_ID"] {
        program.env_remove(agent);
    }
    if by_agent {
        program.env("CLAUDECODE", "1");
    }
    if with_home {
        program.env("PROJECT_TRANSFER_HOME", file.join("home"));
    }
    (program.output().unwrap(), dir)
}

fn said(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn an_agent_gets_no_copy_of_a_build_under_development() {
    let (out, _dir) = started(true, false);
    let said = said(&out);
    assert_eq!(out.status.code(), Some(1), "{said}");
    // Its own words, not the data home's: it came before anything was opened.
    assert!(said.contains("Project Transfer did not start"), "{said}");
    assert!(said.contains("`cargo test --no-run`"), "{said}");
    assert!(!said.contains("could not create"), "{said}");
}

#[test]
fn a_person_and_an_agent_with_a_data_home_get_past_the_check() {
    for (by_agent, with_home) in [(false, false), (true, true)] {
        let (out, _dir) = started(by_agent, with_home);
        let said = said(&out);
        // Each goes on to its data home, which this test made impossible.
        assert!(said.contains("could not create"), "{said}");
        assert!(!said.contains("did not start"), "{said}");
    }
}
