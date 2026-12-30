//! What a run printed stays in the history of both computers: the one that
//! ran it and the one that asked.
#![cfg(unix)]

use crate::chain_support::{chain, step};
use crate::core_support::wait;
use crate::remote_support::*;
use project_transfer::core::{Action, AppCore, Outcome, RunStatus};
use project_transfer::model::groups::Row;
use project_transfer::model::{CommandId, ProjectId};
use project_transfer::secrets::{Secret, SecretId};

/// The output of the newest run of a row, once that run is over.
fn kept(core: &AppCore, project: ProjectId, row: Row) -> Vec<(bool, String)> {
    let newest = || {
        let s = core.state();
        s.history.recent(project, row).next().cloned()
    };
    wait(core, "the run to end in the history", |s| {
        let run = s.history.recent(project, row).next();
        run.is_some_and(|r| r.outcome != Outcome::Running)
    });
    let run = newest().unwrap();
    let lines = run.output.lines();
    lines.map(|l| (l.stderr, l.text.clone())).collect()
}

fn said(lines: &[(bool, String)]) -> Vec<(bool, &str)> {
    lines.iter().map(|(e, t)| (*e, t.as_str())).collect()
}

#[test]
fn both_computers_keep_what_a_run_printed() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    // One output after the other: which comes first is up to the system.
    let line = "echo building; sleep 0.3; echo wrong >&2; exit 2";
    let build = pair.offered(garden, "Build", line);
    let there = |id: CommandId| Row::There(pair.host_id, id);
    pair.run(garden, build, &[]);
    pair.finished(build);
    let all = [(false, "building"), (true, "wrong")];
    let host = kept(&pair.host, garden, Row::Here(build));
    assert_eq!(said(&host), all);
    let sandbox = kept(&pair.sandbox, garden, there(build));
    assert_eq!(said(&sandbox), all);

    // A chain's, on both, and the step's own beside it on the host.
    let release = pair.offered_chain(garden, "Release", chain([step(build)]));
    pair.run(garden, release, &[]);
    let shown = pair.finished(release);
    let sandbox = kept(&pair.sandbox, garden, there(release));
    assert_eq!(said(&sandbox), printed(&shown));
    assert!(sandbox.contains(&(true, "wrong".into())));
    assert_eq!(kept(&pair.host, garden, Row::Here(release)), sandbox);
    let host = kept(&pair.host, garden, Row::Here(build));
    assert_eq!(said(&host), all);
    // Which the computer that asked never hears of as a run of its own.
    let s = pair.sandbox.state();
    assert_eq!(s.history.recent(garden, there(build)).count(), 1);
}

/// The host turns it away, so it has no run to keep. The one that asked
/// keeps why.
#[test]
fn a_run_that_was_turned_away_leaves_the_reason() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let build = pair.offered(garden, "Build", "echo built");
    std::fs::remove_dir_all(dh.path().join("src/garden")).unwrap();
    pair.run(garden, build, &[]);
    let RunStatus::Failed(why) = pair.finished(build).status else {
        panic!("it ran");
    };
    let row = Row::There(pair.host_id, build);
    let sandbox = kept(&pair.sandbox, garden, row);
    assert_eq!(said(&sandbox), [(true, why.as_str())]);
}

/// The log of this whole test program from now on, whatever thread it is of.
fn log() -> impl Fn() -> String {
    #[derive(Clone, Default)]
    struct Log(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for Log {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let log = Log::default();
    let sink = log.clone();
    let lines = tracing_subscriber::fmt().with_ansi(false);
    lines.with_writer(move || sink.clone()).init();
    move || String::from_utf8_lossy(&log.0.lock().unwrap()).into_owned()
}

/// Neither the log nor any other file has a word of it, nor of what the
/// other computer gave the run. The value of a shared secret is in its own
/// file alone.
#[test]
fn what_a_run_printed_stays_out_of_every_file() {
    let log = log();
    fn files(dir: &std::path::Path, all: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            match path.is_dir() {
                true => files(&path, all),
                false => all.push(path),
            }
        }
    }
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    // The script is saved, and doesn't have the words it prints.
    let line = "echo private-$((40 + 2)) $INPUT_CITY ${#TOKEN}";
    let build = pair.offered(garden, "Say it", line);
    let token = Secret {
        id: SecretId::new_v4(),
        name: "TOKEN".into(),
        value: "hushed-43".into(),
    };
    let to = Some(vec![(garden, build)]);
    pair.host.act(Action::SaveSecret(token, to));
    pair.host.settle();
    pair.run(garden, build, &[("INPUT_CITY", "Lisbon-44")]);
    pair.finished(build);
    let row = Row::There(pair.host_id, build);
    let printed = kept(&pair.sandbox, garden, row);
    assert_eq!(said(&printed), [(false, "private-42 Lisbon-44 9")]);
    kept(&pair.host, garden, Row::Here(build));
    let private = ["private-42", "Lisbon-44", "hushed-43"];
    for (core, dir) in [(&pair.host, &dh), (&pair.sandbox, &ds)] {
        // Saves everything it keeps.
        let minutes = 17.try_into().unwrap();
        core.act(Action::SetRemoteTimeout(minutes));
        core.settle();
        let mut all = Vec::new();
        files(&dir.path().join("home"), &mut all);
        assert!(all.iter().any(|f| f.ends_with("instance.json")), "{all:?}");
        for file in all {
            let bytes = std::fs::read(&file).unwrap();
            let text = String::from_utf8_lossy(&bytes);
            let own = file.ends_with("shared-secrets.json");
            for word in private.iter().filter(|w| !own || **w != "hushed-43") {
                assert!(!text.contains(word), "{word} in {}", file.display());
            }
        }
    }
    let log = log();
    assert!(log.contains("with values for [CITY]"), "{log}");
    assert!(!private.iter().any(|w| log.contains(w)), "{log}");
}
