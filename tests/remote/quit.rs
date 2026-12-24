//! The installer tells a running copy to quit with a signal before it
//! replaces it, as a desktop does when its user logs out. Such an end has
//! to leave no more behind than closing the window does.
#![cfg(unix)]

use crate::api_support::api;
use crate::core_support::{start, start_with_api};
use crate::remote_support::*;
use project_transfer::commands::command_hash;
use project_transfer::core::Action;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Set in the process that gets the signal, to the folder it works in: the
/// test runs itself there, as a signal ends a whole process.
const COPY_IN: &str = "PT_TEST_COPY_TOLD_TO_QUIT";

#[test]
fn a_copy_told_to_quit_ends_what_it_runs_and_takes_its_address_away() {
    if let Some(dir) = std::env::var_os(COPY_IN) {
        return copy(Path::new(&dir));
    }
    let dir = tempfile::tempdir().unwrap();
    let garden = dir.path().join("host/src/garden");
    let mut copy = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "--nocapture"])
        .arg("quit::a_copy_told_to_quit_ends_what_it_runs_and_takes_its_address_away")
        .env(COPY_IN, dir.path())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    until("the copy to be ready", || dir.path().join("ready").exists());

    // SAFETY: kill(2) takes plain integers, and `copy` hasn't been waited for.
    unsafe { libc::kill(copy.id() as i32, libc::SIGTERM) };
    let mut ended = None;
    until("the copy to quit", || {
        ended = copy.try_wait().unwrap();
        ended.is_some()
    });

    // What still runs says so once it is asked to, and then ends.
    std::fs::write(garden.join("still-there"), "").unwrap();
    std::thread::sleep(Duration::from_secs(2));
    let went_on = |who: &str| garden.join(format!("{who}-went-on")).exists();
    let file = dir.path().join("host/home/control-api.json");
    let left = [went_on("theirs"), went_on("mine"), file.exists()];
    assert_eq!(
        (ended.unwrap().code(), left),
        (Some(0), [false; 3]),
        "how it ended, and what it left: the run of the paired computer, that of its own user, \
         and where its control API was"
    );
}

/// The copy itself: it runs a command for its user and one for a paired
/// computer, and waits for the signal.
fn copy(dir: &Path) {
    let (dh, ds) = (dir.join("host"), dir.join("sandbox"));
    let pair = paired_cores(start_with_api(&dh), start(&ds));
    let garden = project(&pair.host, &dh, "garden");
    let line = |who: &str| {
        format!(
            "touch {who}-started; n=0; while [ ! -e still-there ] && [ $n -lt 900 ]; do \
             sleep 0.1; n=$((n+1)); done; touch {who}-went-on"
        )
    };
    let theirs = pair.offered(garden, "Theirs", &line("theirs"));
    // With `nohup`, or its closing terminal would end it, whatever the app
    // does. The script waits for it, as it ends that terminal by its end.
    let mine = format!(
        "nohup sh -c '{}' & while [ ! -e mine-started ]; do sleep 0.1; done",
        line("mine")
    );
    let mine = command(&pair.host, garden, "Mine", &mine);
    pair.run(garden, theirs, &[]);
    let text = pair.host.state().project(garden).unwrap().clone();
    let text = text.commands.iter().find(|c| c.id == mine).unwrap();
    let hash = Some(command_hash(text));
    pair.host
        .act(Action::RunCommand(garden, mine, hash, vec![], vec![]));
    let started = |who: &str| dh.join(format!("src/garden/{who}-started")).exists();
    until("both commands to run", || {
        started("theirs") && started("mine")
    });
    assert!(api(&pair.host).file.exists());

    pair.host.quit_when_told();
    std::fs::write(dir.join("ready"), "").unwrap();
    // Longer than the test waits, and no longer if that one died.
    std::thread::sleep(Duration::from_secs(120));
    panic!("nobody told it to quit");
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(25));
    }
}
