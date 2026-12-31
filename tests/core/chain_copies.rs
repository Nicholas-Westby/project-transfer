//! What a push or a pull does to the two copies as a step of a chain, where
//! nobody looks it over: it takes nothing away that somebody changed, names
//! what goes, and changes nothing of the project besides its files.

use crate::chain_support::{chain, step};
use crate::chain_two::{OK, Two, name, two};
use crate::core_support::batch::{pair, read};
use crate::core_support::{start, wait_soon as wait};
use crate::listed_sides::request;
use project_transfer::chain::{BuiltIn, Task, With};
use project_transfer::core::{Action, AppCore, RunStatus, TransferState};
use project_transfer::model::Direction;

fn write(two: &Two, there: bool, rel: &str, text: &str) {
    let root = if there { &two.there } else { &two.here };
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// Runs a push, or a pull, and gives back whether it passed and what it said.
fn copy(two: &Two, task: Task, over: bool) -> (bool, String) {
    let b = BuiltIn {
        over,
        ..two.task(task)
    };
    let (status, lines) = two.ran(chain([step(b)]));
    (status == OK, lines.join("\n"))
}

/// Someone there let a script run, which keeps no push from going. It stays
/// one that runs, also with new text, unless the step goes over that.
#[cfg(unix)]
#[test]
fn a_file_that_was_made_executable_there_stays_that() {
    use std::os::unix::fs::PermissionsExt;
    let two = two();
    let script = two.there.join("one.txt");
    let runs = || script.metadata().unwrap().permissions().mode() & 0o111 != 0;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (ok, said) = copy(&two, Task::PushFiles, false);
    let left = format!("Left as it is on {}:\n", name(&two));
    assert!(ok && said.contains(&left), "{said}");
    assert!(said.contains("  one.txt: it was made executable there\nNothing else to copy."));
    write(&two, false, "one.txt", "new text");
    let (ok, said) = copy(&two, Task::PushFiles, false);
    assert!(ok && !said.contains("Left as it is"), "{said}");
    assert_eq!((read(&script).as_str(), runs()), ("new text", true));
    assert!(copy(&two, Task::PushFiles, true).0);
    assert_eq!((read(&script).as_str(), runs()), ("new text", false));
}

/// What another computer has on record of the project is no reason to take
/// this one's changes for the other's.
#[test]
fn a_chain_that_pushes_to_two_computers_can_run_again() {
    let mut two = two();
    let dc = tempfile::tempdir().unwrap();
    let (a, c) = pair(two.a, start(dc.path()));
    two.a = a;
    let c_id = c.state().me.id;
    let to_c = request(&c, two.web, Direction::Push, false);
    two.a.act(Action::Prepare(to_c));
    wait(&two.a, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    two.a.act(Action::Execute);
    wait(&two.a, "the push", |s| {
        matches!(s.transfer, TransferState::Finished(_))
    });
    two.a.act(Action::DismissTransfer);
    let peer = two.a.state().peer(c_id).unwrap().peer.clone();
    let both = two.saved(chain([
        step(two.task(Task::PushFiles)),
        step(BuiltIn {
            with: Some(With::of(&peer)),
            ..two.task(Task::PushFiles)
        }),
    ]));
    let there = |core: &AppCore| {
        let s = core.state();
        let web = s.project(two.web).unwrap();
        web.folders[0].local_path.clone().unwrap()
    };
    for text in ["first change", "second change, longer", "third"] {
        write(&two, false, "one.txt", text);
        two.start(both);
        let (status, lines) = two.ended(both);
        assert_eq!(status, OK, "{lines:#?}");
        assert_eq!(read(&two.there.join("one.txt")), text);
        assert_eq!(read(&there(&c).join("one.txt")), text);
    }
}

#[test]
fn what_was_removed_there_is_a_change_of_that_computer_too() {
    let two = two();
    let b = name(&two);
    write(&two, false, "docs/a.md", "a");
    write(&two, false, "two.txt", "2");
    assert!(copy(&two, Task::PushFiles, false).0);
    std::fs::remove_file(two.there.join("two.txt")).unwrap();
    std::fs::remove_dir_all(two.there.join("docs")).unwrap();
    write(&two, false, "one.txt", "1 more");
    let (passed, said) = copy(&two, Task::PushFiles, false);
    assert!(!passed, "{said}");
    assert!(
        said.contains(&format!("{b} has changes of its own:")),
        "{said}"
    );
    assert!(said.contains("  two.txt: would be brought back"), "{said}");
    assert!(said.contains("  docs/: would be brought back"), "{said}");
    assert!(!said.contains("a.md"), "{said}");
    assert_eq!(read(&two.there.join("one.txt")), "1");
    assert!(!two.there.join("two.txt").exists());

    let (passed, said) = copy(&two, Task::PushFiles, true);
    assert!(passed, "{said}");
    assert!(said.contains("  two.txt: brought back"), "{said}");
    assert_eq!(read(&two.there.join("docs/a.md")), "a");
    // Then there is nothing of its own there any more.
    write(&two, false, "one.txt", "and more");
    assert!(copy(&two, Task::PushFiles, false).0);
}

#[test]
fn what_goes_is_named() {
    let two = two();
    let b = name(&two);
    write(&two, false, "docs/a.md", "a");
    write(&two, false, "two.txt", "2");
    assert!(copy(&two, Task::PushFiles, false).0);
    std::fs::remove_file(two.here.join("two.txt")).unwrap();
    std::fs::remove_dir_all(two.here.join("docs")).unwrap();
    let (passed, said) = copy(&two, Task::PushFiles, false);
    assert!(passed, "{said}");
    let gone = format!("Gone from {b}, as this computer doesn't have them any more:");
    assert!(said.contains(&gone), "{said}");
    assert!(said.contains("  two.txt: removed"), "{said}");
    assert!(said.contains("  docs/: removed"), "{said}");
    assert!(!said.contains("changes made on"), "{said}");
    assert!(!two.there.join("docs").exists());
}

/// A folder whose files are all gone says more of a mishap than of a wish.
#[test]
fn an_empty_folder_empties_no_other() {
    let two = two();
    let b = name(&two);
    std::fs::remove_file(two.here.join("one.txt")).unwrap();
    std::fs::remove_dir_all(two.here.join("old")).unwrap();
    std::fs::create_dir(two.here.join("empty")).unwrap();
    for over in [false, true] {
        let (passed, said) = copy(&two, Task::PushFiles, over);
        assert!(!passed, "{said}");
        let why = format!(
            "Nothing was copied: `web` has no files on this computer, and a copy of that would \
             remove all 3 files on {b}."
        );
        assert!(said.contains(&why), "{said}");
        assert_eq!(read(&two.there.join("one.txt")), "1");
    }
    // The other way round it is this computer's that would go.
    write(&two, false, "one.txt", "1");
    std::fs::remove_file(two.there.join("one.txt")).unwrap();
    std::fs::remove_dir_all(two.there.join("old")).unwrap();
    let (passed, said) = copy(&two, Task::PullFiles, true);
    assert!(!passed, "{said}");
    assert!(
        said.contains(&format!("`web` has no files on {b}")),
        "{said}"
    );
    assert_eq!(read(&two.here.join("one.txt")), "1");
}

/// The files come and nothing else: no description, and no folder that the
/// project has only there.
#[test]
fn a_pull_changes_nothing_of_the_project_but_its_files() {
    let two = two();
    let extra = two.there.parent().unwrap().join("extra");
    std::fs::create_dir_all(&extra).unwrap();
    std::fs::write(extra.join("x.txt"), "x").unwrap();
    two.b.act(Action::AddFolder(two.web, extra));
    two.b
        .act(Action::SetDescription(two.web, "What B says.".into()));
    two.b.settle();
    write(&two, true, "two.txt", "2");
    let (passed, said) = copy(&two, Task::PullFiles, false);
    assert!(passed, "{said}");
    assert!(said.contains("Pulled 1 file from "), "{said}");
    assert_eq!(read(&two.here.join("two.txt")), "2");
    let s = two.a.state();
    let web = s.project(two.web).unwrap();
    assert_eq!(web.folders.len(), 1);
    assert_eq!(web.description.text, "");
}

/// What a copy that broke off brought over is known the next time, and is no
/// change of the computer it went to.
/// The drive that a folder is on is away on the other computer. A copy made
/// anew would stand where the drive goes once it is back.
#[test]
fn a_folder_that_is_away_is_left_out_and_not_made_anew() {
    let two = two();
    let away = two.there.with_file_name("away");
    std::fs::rename(&two.there, &away).unwrap();
    write(&two, false, "one.txt", "2");
    let b = name(&two);
    let (ok, told) = copy(&two, Task::PushFiles, true);
    let why = format!("Left out `web`, whose folder on {b} isn't there just now.");
    assert!(!ok && told.contains(&why), "{told}");
    assert!(told.contains("Connect the drive it is on"), "{told}");
    assert!(!two.there.exists(), "made anew");

    // Back, it goes on by what both held before.
    std::fs::rename(&away, &two.there).unwrap();
    let (ok, told) = copy(&two, Task::PushFiles, false);
    assert!(ok, "{told}");
    assert_eq!(read(&two.there.join("one.txt")), "2");
}

#[test]
fn a_step_that_was_stopped_goes_on_the_next_time() {
    let two = two();
    let big = vec![7u8; 300 * 1024 * 1024];
    write(&two, false, "a.txt", "small");
    std::fs::write(two.here.join("big.bin"), &big).unwrap();
    let push = two.saved(chain([step(two.task(Task::PushFiles))]));
    two.start(push);
    wait(&two.a, "the first file", |_| {
        two.there.join("a.txt").exists()
    });
    two.a.act(Action::StopCommand(push));
    let (status, lines) = two.ended(push);
    assert_eq!(status, RunStatus::Exited(None), "{lines:#?}");
    assert!(!two.there.join("big.bin").exists());
    // Both have it, and only this computer changes it now.
    write(&two, false, "a.txt", "small, and changed");
    std::fs::write(two.here.join("big.bin"), "less").unwrap();
    two.start(push);
    let (status, lines) = two.ended(push);
    assert_eq!(status, OK, "{lines:#?}");
    assert_eq!(read(&two.there.join("a.txt")), "small, and changed");
}
