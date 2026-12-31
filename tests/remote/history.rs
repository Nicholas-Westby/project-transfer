//! Local commands use the same session history, even without pairing.
#![cfg(unix)]
use crate::core_support::{start, wait};
use crate::remote_support::{command, project};
use project_transfer::commands::command_hash;
use project_transfer::core::{Action, Outcome};
use project_transfer::model::groups::Row;

#[test]
fn local_runs_keep_their_own_values_only_until_cleared_or_restarted() {
    let dir = tempfile::tempdir().unwrap();
    let here = start(dir.path());
    let garden = project(&here, dir.path(), "garden");
    let id = command(&here, garden, "Version", r#"test -n "$INPUT_TAG""#);
    let hash = command_hash(&here.state().project(garden).unwrap().commands[0]);
    let row = Row::Here(id);
    let run = |value: &str| {
        here.act(Action::RunCommand(
            garden,
            id,
            Some(hash.clone()),
            vec![("INPUT_TAG".into(), value.into())],
            vec![],
        ));
        wait(&here, "the latest local run to finish", |s| {
            s.history.recent(garden, row).next().is_some_and(|run| {
                run.parameters == [("INPUT_TAG".into(), value.into())]
                    && run.outcome == Outcome::Exited(0)
            })
        });
    };
    run("first-tag");
    run("second-tag");
    assert_eq!(here.state().history.recent(garden, row).count(), 2);
    here.act(Action::ClearHistory(garden, row));
    here.settle();
    assert!(here.state().history.recent(garden, row).next().is_none());
    run("private-tag");
    let minutes = 17.try_into().unwrap();
    here.act(Action::SetRemoteTimeout(minutes));
    here.settle();
    drop(here);
    for name in ["instance.json", "projects.json"] {
        let file = std::fs::read_to_string(dir.path().join("home").join(name)).unwrap();
        assert!(!file.contains("private-tag"));
    }
    let again = start(dir.path());
    assert_eq!(again.state().me.remote_timeout, minutes);
    assert!(again.state().history.recent(garden, row).next().is_none());
    // It still writes its settings, and would leave the folder behind.
    again.settle();
}
