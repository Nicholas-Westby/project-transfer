//! Chains with steps that the app does itself, on the computer that its user
//! runs them on: files to and from a paired computer, a look at how the two
//! copies differ, a report on this computer and a backup.

use crate::chain_support::{chain, named, on, step};
use crate::chain_two::{FAILED, OK, Two, name, two};
use crate::core_support::ALL;
use crate::core_support::batch::{project, read};
use crate::core_support::{NONE, wait_soon as wait};
use crate::listed_sides::request;
use project_transfer::chain::{BuiltIn, Task, When};
use project_transfer::command_text::CommandText;
use project_transfer::core::{Action, AppCore, RunStatus, TransferState};
use project_transfer::model::Direction;

#[test]
fn a_push_a_look_and_a_pull_go_one_after_the_other() {
    let two = two();
    let b = name(&two);
    two.a.act(Action::AddCommand(
        two.web,
        CommandText::new("Write", "echo built > built.txt"),
    ));
    two.a.settle();
    let write = named(two.a.state().project(two.web).unwrap(), "Write");
    let steps = chain([
        step(two.task(Task::CompareProject)),
        step(write),
        step(two.task(Task::PushFiles)),
        step(two.task(Task::TransferStatus)),
        step(two.task(Task::PullFiles)),
    ]);
    let (status, lines) = two.ran(steps);
    assert_eq!(status, OK, "{lines:#?}");
    let want = [
        format!("1 Compare project with {b}"),
        format!("`web` on this computer matches the copy on {b}."),
        "passed in <time>.".into(),
        "2 Write".into(),
        "passed in <time>.".into(),
        format!("3 Push files to {b}"),
        format!("Pushed 1 file to {b}"),
        "passed in <time>.".into(),
        format!("4 Transfer status with {b}"),
        format!("`web` on this computer matches the copy on {b}."),
        "passed in <time>.".into(),
        format!("5 Pull files from {b}"),
        "Nothing to copy: both copies hold the same.".into(),
        "passed in <time>.".into(),
    ];
    assert_eq!(lines.len(), want.len(), "{lines:#?}");
    for (line, want) in lines.iter().zip(&want) {
        // How long a push took is said with it.
        let line = line.split(" in ").next().unwrap();
        let want = want.split(" in ").next().unwrap();
        assert!(line.ends_with(want), "{line:?} is not {want:?}");
    }
    assert!(two.there.join("built.txt").exists());
    // Nothing of it took the window's one place for a transfer.
    assert_eq!(two.a.state().transfer, TransferState::Idle);
    wait(&two.b, "the arrival", |s| s.arrivals.len() == 2);
}

/// A step has no place in the window, and leaves the one there to its user.
/// Stop ends the wait.
#[test]
fn a_push_waits_for_the_preview_that_is_open_in_the_window() {
    let two = two();
    two.edit(Some("1 more"), None);
    let open = request(&two.b, two.web, Direction::Push, false);
    two.a.act(Action::Prepare(open));
    wait(&two.a, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    let id = two.saved(chain([step(two.task(Task::PushFiles))]));
    for stopped in [true, false] {
        two.start(id);
        wait(&two.a, "the step to say what it waits for", |s| {
            let run = &s.command_runs[&id];
            run.at.as_deref() == Some("Waiting for the transfer in the window on this computer")
        });
        assert_eq!(read(&two.there.join("one.txt")), "1");
        assert!(matches!(two.a.state().transfer, TransferState::Ready(_)));
        let ends = match stopped {
            true => Action::StopCommand(id),
            false => Action::DismissTransfer,
        };
        two.a.act(ends);
        let (status, lines) = two.ended(id);
        assert_eq!(status == OK, !stopped, "{status:?}: {lines:#?}");
    }
    assert_eq!(read(&two.there.join("one.txt")), "1 more");
}

/// Nobody looks a step over, so by itself it takes nothing away from the
/// computer it copies to. It says which files are in the way.
#[test]
fn a_push_stops_before_it_goes_over_what_the_other_computer_changed() {
    let two = two();
    let b = name(&two);
    two.edit(None, Some("changed there"));
    std::fs::write(two.here.join("new.txt"), "new").unwrap();
    let push = two.task(Task::PushFiles);
    let (status, lines) = two.ran(chain([step(push.clone())]));
    assert!(
        matches!(status, RunStatus::Failed(_) | FAILED),
        "{status:?}"
    );
    let text = lines.join("\n");
    assert!(
        text.contains(&format!("{b} has changes of its own:")),
        "{text}"
    );
    assert!(text.contains("  one.txt: would be replaced"), "{text}");
    assert!(text.contains("Nothing was copied"), "{text}");
    assert_eq!(read(&two.there.join("one.txt")), "changed there");
    assert!(!two.there.join("new.txt").exists());

    // Unless the step says so. Then it tells what it took.
    let over = BuiltIn { over: true, ..push };
    let (status, lines) = two.ran(chain([step(over)]));
    assert_eq!(status, OK, "{lines:#?}");
    let text = lines.join("\n");
    assert!(text.contains("  one.txt: replaced"), "{text}");
    assert_eq!(read(&two.there.join("one.txt")), "1");
    assert_eq!(read(&two.there.join("new.txt")), "new");
}

#[test]
fn a_look_that_finds_a_difference_fails_so_that_a_later_step_can_act_on_it() {
    let two = two();
    let b = name(&two);
    two.edit(None, Some("changed there, and longer"));
    let steps = chain([
        step(two.task(Task::CompareProject)),
        on(When::AnyFailed, step(two.task(Task::PullFiles))),
    ]);
    let (status, lines) = two.ran(steps);
    let text = lines.join("\n");
    assert_eq!(status, FAILED, "{text}");
    assert!(text.contains("  web/one.txt: changed"), "{text}");
    assert!(text.contains("failed after <time>."), "{text}");
    assert!(!text.contains("exit code"), "{text}");
    assert!(text.contains(&format!("Pulled 1 file from {b}")), "{text}");
    assert_eq!(read(&two.here.join("one.txt")), "changed there, and longer");
}

#[test]
fn a_backup_and_a_report_on_this_computer_need_no_other_one() {
    let two = two();
    let steps = chain([
        step(two.task(Task::Backup)),
        step(two.task(Task::Environment)),
    ]);
    let (status, lines) = two.ran(steps);
    let text = lines.join("\n");
    assert_eq!(status, OK, "{text}");
    let folder = two.da.path().join("home").join("backups");
    let saved: Vec<_> = std::fs::read_dir(&folder).unwrap().flatten().collect();
    assert_eq!(saved.len(), 1);
    let saved = saved[0].path();
    assert!(text.contains(&saved.display().to_string()), "{text}");
    assert!(read(&saved).contains("\"web\""));
    assert!(text.contains("Project Transfer"), "{text}");

    // The report needs no folder of the project either.
    std::fs::remove_dir_all(&two.here).unwrap();
    let (status, lines) = two.ran(chain([step(two.task(Task::Environment))]));
    assert_eq!(status, OK, "{lines:#?}");
}

#[test]
fn a_step_with_a_computer_that_is_gone_or_refuses_says_so() {
    let two = two();
    let b = name(&two);
    let a_id = two.a.state().me.id;
    let id = two.saved(chain([step(two.task(Task::PushFiles))]));
    two.b.act(Action::SetAllows(a_id, NONE));
    two.b.settle();
    two.start(id);
    let (_, lines) = two.ended(id);
    let text = lines.join("\n");
    assert!(text.contains(&b), "{text}");
    assert!(text.contains("push"), "{text}");
    two.b.act(Action::SetAllows(a_id, ALL));
    two.b.settle();
    let b_id = two.b.state().me.id;
    two.a.act(Action::Unpair(b_id));
    two.a.settle();
    two.start(id);
    let (_, lines) = two.ended(id);
    let text = lines.join("\n");
    assert!(text.contains("no longer paired"), "{text}");
    // The chain still says which one that was.
    assert!(text.contains(&format!("Push files to {b}")), "{text}");
}

/// A project that the other computer never had has no folder there, and only
/// its user says where one goes.
#[test]
fn a_push_of_a_project_that_is_new_there_is_left_to_its_page() {
    let two = two();
    let docs = project(&two.a, two.da.path(), "docs", &[("a.md", "a")]);
    let two = Two { web: docs, ..two };
    let (_, lines) = two.ran(chain([step(two.task(Task::PushFiles))]));
    let text = lines.join("\n");
    assert!(text.contains("nothing was copied"), "{text}");
    assert!(two.b.state().project(docs).is_none());
}

/// Once a computer goes by another name, the chains here call it by that,
/// and one that was looked over still runs.
#[test]
fn a_computer_that_is_renamed_is_renamed_in_the_chains() {
    let two = two();
    let id = two.saved(chain([step(two.task(Task::PushFiles))]));
    let title = |core: &AppCore| {
        let s = core.state();
        let p = s.project(two.web).unwrap();
        let c = p.commands.iter().find(|c| c.id == id).unwrap();
        let chain = c.chain.as_ref().unwrap();
        chain.built_ins()[0].title()
    };
    assert_eq!(title(&two.a), format!("Push files to {}", name(&two)));
    two.b.act(Action::Rename("Travel laptop".into()));
    two.b.settle();
    wait(&two.a, "the new name", |s| {
        let p = s.project(two.web).unwrap();
        let c = p.commands.iter().find(|c| c.id == id).unwrap();
        let chain = c.chain.as_ref().unwrap();
        chain.built_ins()[0].title() == "Push files to Travel laptop"
    });
    two.start(id);
    let (status, lines) = two.ended(id);
    assert_eq!(status, OK, "{lines:#?}");
}
