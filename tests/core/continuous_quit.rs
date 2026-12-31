//! A copy that a signal tells to quit, as the installer does before it
//! replaces it, says that its continuous push is over, as one does whose
//! window is closed.
#![cfg(unix)]

use crate::core_support::continuous::*;
use crate::core_support::{start_paced, wait};
use project_transfer::core::Action;
use project_transfer::model::Direction;
use project_transfer::remote_commands::Stops;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Set in the process that gets the signal, to the folder it works in and to
/// where the other computer is: the test runs itself there, as a signal ends
/// a whole process.
const COPY: &str = "PT_TEST_COPY_WITH_A_PUSH_ON";

#[test]
fn a_copy_told_to_quit_says_that_it_is_over() {
    if let Ok(copy) = std::env::var(COPY) {
        let (dir, there) = copy.split_once('\n').unwrap();
        return pushes_until_told_to_quit(dir.as_ref(), there);
    }
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    t.command(Direction::Push, Stops::IdleHour);
    let end = format!("{} ended its continuous push of `garden`.", t.a_name());
    let Two { a, b, door, .. } = t;
    drop(a);
    let mut copy = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "--nocapture"])
        .arg("continuous_quit::a_copy_told_to_quit_says_that_it_is_over")
        .env(COPY, format!("{}\n{}", da.path().display(), door.at))
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    wait(&b, "B to show it", |s| s.continuous.len() == 1);
    // SAFETY: kill(2) takes plain integers, and `copy` hasn't been waited for.
    unsafe { libc::kill(copy.id() as i32, libc::SIGTERM) };
    wait(&b, "B to hear of the end", |s| s.continuous.is_empty());
    let said = activity(&b).pop().unwrap();
    assert!(said.starts_with(&end), "{said}");
    assert_eq!(copy.wait().unwrap().code(), Some(0));
}

fn pushes_until_told_to_quit(dir: &std::path::Path, there: &str) {
    let a = start_paced(dir, quick(), true);
    a.act(Action::AddByAddress(there.into()));
    wait(&a, "B to be back", |s| s.peers[0].online);
    let garden = a.state().projects[0].clone();
    a.quit_when_told();
    a.act(Action::RunContinuous(garden.id, garden.commands[0].id));
    // Longer than the test waits, and no longer if that one died.
    std::thread::sleep(Duration::from_secs(120));
    panic!("nobody told it to quit");
}
