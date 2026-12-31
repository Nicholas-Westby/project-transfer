//! What somebody saves on the computer that gets the files while a chain's
//! step is still copying. Nobody looks such a copy over, and it says that it
//! goes over no change made there, unless the step is set to.

use crate::chain_support::{chain, step};
use crate::chain_two::{OK, ended, saved, start};
use crate::core_support::batch::read;
use crate::core_support::continuous::{Two, save, two};
use crate::core_support::wait;
use project_transfer::chain::{BuiltIn, Task, With};
use project_transfer::core::RunStatus;
use project_transfer::model::CommandId;

/// A large file, which goes before any other one here.
const FILM: &str = "a film.bin";

fn copies(t: &Two, task: Task, over: bool) -> CommandId {
    let peer = t.a.state().peer(t.b_id).unwrap().peer.clone();
    let copy = BuiltIn {
        task,
        with: Some(With::of(&peer)),
        over,
    };
    saved(&t.a, t.web, chain([step(copy)]))
}

/// `plan.md` goes one way after a large file. Before its turn comes, its user
/// there saves it. Gives back how the step ended, what it said and the text
/// that the file has now.
fn meanwhile(task: Task, over: bool) -> (RunStatus, String, String) {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[(FILM, "x"), ("plan.md", "one")]);
    let (from, to) = match task {
        Task::PushFiles => (&t.here, &t.there),
        _ => (&t.there, &t.here),
    };
    save(&from.join(FILM), &"0123456789abcdef".repeat(1 << 20));
    save(&from.join("plan.md"), "two");
    t.door.slow(20);
    t.door.answers_late(20);
    let id = copies(&t, task, over);
    start(&t.a, t.web, id);
    wait(&t.a, "the film to be on its way", |s| {
        let run = s.command_runs.get(&id);
        run.and_then(|r| r.at.as_deref())
            .is_some_and(|at| at.contains(" of "))
    });
    save(&to.join("plan.md"), "saved there just now");
    t.door.slow(0);
    t.door.answers_late(0);
    let (status, said) = ended(&t.a, id);
    let now = read(&to.join("plan.md"));
    if status != OK {
        // It is a change made there by the next time.
        start(&t.a, t.web, id);
        let (again, said) = ended(&t.a, id);
        let said = said.join("\n");
        assert!(matches!(again, RunStatus::Failed(_)), "{again:?}: {said}");
        assert!(
            said.contains("has changes of its own:\n  plan.md: "),
            "{said}"
        );
        assert_eq!(read(&to.join("plan.md")), "saved there just now");
    }
    (status, said.join("\n"), now)
}

#[test]
fn a_copy_goes_over_nothing_that_changes_while_it_runs() {
    for task in [Task::PushFiles, Task::PullFiles] {
        let (status, said, now) = meanwhile(task, false);
        assert_eq!(status, RunStatus::Exited(Some(1)), "{task:?}: {said}");
        assert_eq!(now, "saved there just now", "{task:?}");
        let why = "changed just now, so it was left as it is.";
        let told = said
            .lines()
            .any(|l| l.contains("plan.md") && l.contains(why));
        assert!(told, "{task:?}: {said}");
    }
}

#[test]
fn one_that_is_set_to_go_over_changes_does() {
    for task in [Task::PushFiles, Task::PullFiles] {
        let (status, said, now) = meanwhile(task, true);
        assert_eq!((status, now.as_str()), (OK, "two"), "{task:?}: {said}");
    }
}
