//! Stop ends one whatever it is at, at once and for good: nothing that it
//! waits for just then keeps it on.

use crate::core_support::batch::{project, read};
use crate::core_support::continuous::*;
use crate::core_support::wait;
use project_transfer::core::{Action, ContinuousPace, OnNow, RunStatus, TransferState};
use project_transfer::model::{CommandId, Direction};
use project_transfer::remote_commands::Stops;
use std::path::Path;
use std::time::{Duration, Instant};

/// How long a computer that hangs takes for each answer.
const HANGS: u64 = 60_000;
/// How long the system may take to tell of a change. A busy Mac takes longest.
const TELLS: Duration = Duration::from_secs(2);

/// Stops it here, which takes no longer than a busy computer needs, and gives
/// what it printed.
fn stops(t: &Two, id: CommandId) -> Vec<String> {
    let at = Instant::now();
    t.a.act(Action::StopCommand(id));
    let (status, _) = t.over(id);
    let took = at.elapsed();
    assert!(took < Duration::from_secs(5), "it took {took:?}");
    assert_eq!(status, RunStatus::Exited(None));
    let printed = t.printed(id);
    assert_eq!(printed.last().unwrap(), "Stopped.");
    printed
}

/// Nothing that changes goes any more, although it could.
fn stays_off(t: &Two) {
    t.door.answers_late(0);
    t.door.open();
    save(&t.here.join("after.md"), "never goes");
    std::thread::sleep(Duration::from_millis(600));
    assert!(!t.there.join("after.md").exists());
    let s = t.a.state();
    assert!(s.continuous.is_empty(), "{:#?}", s.continuous);
}

/// It says that a change here never got to B, and `why`.
fn never_went(t: &Two, printed: &[String], why: &str) {
    let what = "Nothing that changed here in the last ";
    let end = format!(
        " went to {}, as {why}. It goes the next time this runs.",
        t.b_name()
    );
    let said = printed
        .iter()
        .any(|l| l.starts_with(what) && l.ends_with(&end));
    assert!(said, "{why}: {printed:#?}");
}

fn is(t: &Two, id: CommandId, now: OnNow) {
    wait(&t.a, &format!("it to be {now:?}"), |s| {
        s.ongoing(id).is_some_and(|o| o.now == now)
    });
}

fn garden() -> (tempfile::TempDir, tempfile::TempDir, Two) {
    garden_with(quick())
}

fn garden_with(pace: ContinuousPace) -> (tempfile::TempDir, tempfile::TempDir, Two) {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two_with(da.path(), db.path(), &[("plan.md", "one")], pace);
    (da, db, t)
}

/// With a push that is on and that the system tells of changes. It is on
/// before that begins, and of what is saved in between nobody tells: only the
/// look after that finds it.
fn pushing(pace: ContinuousPace) -> (tempfile::TempDir, tempfile::TempDir, Two, CommandId) {
    let (da, db, t) = garden_with(pace);
    let id = t.on(Direction::Push);
    save(&t.here.join("first.md"), "1");
    arrives(&t.there.join("first.md"), "1");
    t.settles(id);
    (da, db, t, id)
}

#[test]
fn before_the_other_computer_answered_at_all() {
    for direction in [Direction::Push, Direction::Pull] {
        let (_da, _db, t) = garden();
        let id = t.command(direction, Stops::Never);
        t.door.answers_late(HANGS);
        t.run(id);
        is(&t, id, OnNow::Starting);
        stops(&t, id);
        stays_off(&t);
    }
}

#[test]
fn while_the_other_computer_hangs() {
    let (_da, _db, t) = garden();
    let id = t.on(Direction::Push);
    t.door.answers_late(HANGS);
    save(&t.here.join("plan.md"), "two");
    // Long enough for a pass to begin, which waits for its answers.
    std::thread::sleep(Duration::from_millis(500));
    stops(&t, id);
    stays_off(&t);
}

#[test]
fn while_the_other_computer_is_off() {
    let (_da, _db, t, id) = pushing(quick());
    t.door.close();
    save(&t.here.join("plan.md"), "two");
    is(&t, id, OnNow::Offline);
    std::thread::sleep(TELLS);
    let printed = stops(&t, id);
    never_went(&t, &printed, "it couldn't be reached");
    stays_off(&t);
    assert_eq!(read(&t.there.join("plan.md")), "one");
    // As it says there.
    t.run(id);
    arrives(&t.there.join("plan.md"), "two");
}

#[test]
fn while_its_passes_fail() {
    let (_da, _db, t) = garden();
    let id = t.on(Direction::Push);
    let locked = t.here.join("locked");
    save(&locked.join("key.md"), "k");
    arrives(&t.there.join("locked/key.md"), "k");
    // Left out, all that is in it would look removed.
    let shut = shut(&locked);
    save(&t.here.join("plan.md"), "two");
    is(&t, id, OnNow::Trouble);
    let printed = stops(&t, id);
    never_went(&t, &printed, "the last pushes failed");
    drop(shut);
    stays_off(&t);
    assert_eq!(read(&t.there.join("plan.md")), "one");
}

/// Keeps everybody from looking into `folder` for as long as it is held.
#[cfg(windows)]
fn shut(folder: &Path) -> Box<dyn std::any::Any> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    let mut alone = std::fs::OpenOptions::new();
    alone.read(true).share_mode(0);
    alone.custom_flags(FILE_FLAG_BACKUP_SEMANTICS);
    let held = std::cell::RefCell::new(None);
    // A look may be at it just now.
    until("the folder to be shut", || {
        *held.borrow_mut() = alone.open(folder).ok();
        held.borrow().is_some()
    });
    Box::new(held)
}

#[cfg(unix)]
fn shut(folder: &Path) -> Box<dyn std::any::Any> {
    use std::os::unix::fs::PermissionsExt;
    struct Shut(std::path::PathBuf);
    let mode = std::fs::Permissions::from_mode;
    impl Drop for Shut {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
        }
    }
    std::fs::set_permissions(folder, mode(0o000)).unwrap();
    Box::new(Shut(folder.to_path_buf()))
}

#[test]
fn while_a_folder_there_is_left_out() {
    let (_da, _db, t) = garden();
    let id = t.on(Direction::Push);
    let moved = t.there.with_file_name("moved");
    until("the folder to be moved", || {
        std::fs::rename(&t.there, &moved).is_ok()
    });
    save(&t.here.join("plan.md"), "two");
    is(&t, id, OnNow::Away);
    stops(&t, id);
    let said = activity(&t.a).pop().unwrap();
    let end = "A folder was left out, for the reason in its output.";
    assert!(said.ends_with(end), "{said}");
    std::fs::rename(&moved, &t.there).unwrap();
    stays_off(&t);
    assert_eq!(read(&t.there.join("plan.md")), "one");
}

/// Someone types a last word and stops it at once.
#[test]
fn before_a_file_is_left_alone() {
    let mut pace = quick();
    (pace.quiet, pace.most) = (TELLS * 4, TELLS * 4);
    let (_da, _db, t, id) = pushing(pace);
    stops_after_a_save(&t, id);
}

/// The system told of the other file first, and that one went as the two
/// computers found each other again. Of the next nobody tells until both are
/// left alone.
#[test]
fn before_a_file_is_left_alone_that_was_saved_right_after_another() {
    let mut pace = quick();
    (pace.quiet, pace.most) = (TELLS * 60, TELLS * 60);
    let (_da, _db, t) = garden_with(pace);
    let id = t.on(Direction::Push);
    // It is watched by then, so the system tells of the first one too.
    std::thread::sleep(TELLS);
    t.door.close();
    save(&t.here.join("first.md"), "1");
    is(&t, id, OnNow::Offline);
    t.door.open();
    arrives(&t.there.join("first.md"), "1");
    t.waits(id);
    stops_after_a_save(&t, id);
}

fn stops_after_a_save(t: &Two, id: CommandId) {
    save(&t.here.join("plan.md"), "two");
    std::thread::sleep(TELLS);
    let printed = stops(t, id);
    let end = format!(
        " may not have gone to {}, as it was stopped before that. It goes the next time this runs.",
        t.b_name()
    );
    let mut said = printed.iter();
    assert!(said.any(|l| l.ends_with(&end)), "{printed:#?}");
    stays_off(t);
    assert_eq!(read(&t.there.join("plan.md")), "one");
}

#[test]
fn while_a_transfer_is_open_here() {
    let (_da, _db, t, id) = pushing(quick());
    t.a.act(Action::Prepare(t.ask(Direction::Pull)));
    wait(&t.a, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    save(&t.here.join("plan.md"), "two");
    is(&t, id, OnNow::GivesWay);
    // It can have waited already before that, for a look of its own.
    std::thread::sleep(TELLS);
    let printed = stops(&t, id);
    never_went(&t, &printed, "it was still waiting for its turn");
    t.a.act(Action::DismissTransfer);
    stays_off(&t);
    assert_eq!(read(&t.there.join("plan.md")), "one");
}

/// One writes files at a time. The other one waits, says so once that takes
/// a while, and can be stopped by itself.
#[test]
fn while_it_waits_for_another_one() {
    let (da, _db, t) = garden();
    let push = t.on(Direction::Push);
    let other = project(&t.a, da.path(), "second", &[("b.md", "one")]);
    let second = Two {
        web: other,
        here: da.path().join("src/second"),
        there: t.there.with_file_name("second"),
        ..t
    };
    second.transfer(Direction::Push);
    let id = second.on(Direction::Push);
    second.door.slow(40);
    let film = "0123456789abcdef".repeat(1 << 20);
    let garden = second.here.with_file_name("garden");
    save(&garden.join("film.bin"), &film);
    wait(&second.a, "the first one to be busy", |s| {
        let on = s.ongoing(push);
        on.is_some_and(|o| matches!(o.now, OnNow::Moving { files: 1, .. }))
    });
    save(&second.here.join("b.md"), "two");
    is(&second, id, OnNow::Queues);
    let printed = stops(&second, id);
    never_went(&second, &printed, "it was still waiting for its turn");
    let on = second
        .a
        .state()
        .continuous
        .iter()
        .map(|o| o.command)
        .collect::<Vec<_>>();
    assert_eq!(on, [Some(push)], "the other one goes on");
    second.door.slow(0);
    arrives(
        &second.there.with_file_name("garden").join("film.bin"),
        &film,
    );
    assert_eq!(read(&second.there.join("b.md")), "one");
}

/// Its user there stops it while nothing can be told here. It is over there
/// at once, and doesn't begin anew once this computer is back.
#[test]
fn by_the_other_user_while_the_two_have_no_connection() {
    let (_da, _db, t) = garden();
    let id = t.on(Direction::Push);
    let theirs = t.b.state().continuous[0].id;
    t.door.close();
    t.b.act(Action::StopTheirs(theirs));
    wait(&t.b, "it to be over there", |s| s.continuous.is_empty());
    save(&t.here.join("plan.md"), "two");
    is(&t, id, OnNow::Offline);
    t.door.open();
    t.over(id);
    let why = format!("Stopped: it was stopped on {}.", t.b_name());
    assert_eq!(*t.printed(id).last().unwrap(), why);
    stays_off(&t);
    assert_eq!(read(&t.there.join("plan.md")), "one");
}
