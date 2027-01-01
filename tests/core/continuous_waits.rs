//! One that ends once nothing changed for a while: what waits for its turn or
//! is on its way did change, however long that takes.

use crate::continuous_drives::with_photos;
use crate::core_support::batch::read;
use crate::core_support::continuous::*;
use crate::core_support::wait;
use project_transfer::core::{Action, ContinuousPace, OnNow, TransferState};
use project_transfer::model::{CommandId, Direction};
use project_transfer::remote_commands::{Continuous, Stops};
use std::path::Path;
use std::time::Duration;

/// 15 minutes, here.
const IDLE: Duration = Duration::from_secs(3);

fn pace() -> ContinuousPace {
    ContinuousPace {
        minute: IDLE / 15,
        ..quick()
    }
}

fn garden(da: &Path, db: &Path) -> Two {
    two_with(da, db, &[("plan.md", "one"), ("film.bin", "x")], pace())
}

/// Is on in `direction`, and ends by itself.
fn idle(t: &Two, direction: Direction) -> CommandId {
    let id = t.command(direction, Stops::Idle(15));
    t.run(id);
    t.waits(id);
    id
}

fn is(t: &Two, id: CommandId, now: OnNow) {
    wait(&t.a, &format!("it to be {now:?}"), |s| {
        s.ongoing(id).is_some_and(|o| o.now == now)
    });
}

/// 16 MiB, which take 5 s.
fn film(t: &Two, id: CommandId) -> String {
    t.door.slow(20);
    let film = "0123456789abcdef".repeat(1 << 20);
    save(&t.here.join("film.bin"), &film);
    wait(&t.a, "the file to be on its way", |s| {
        let on = s.ongoing(id);
        on.is_some_and(|o| matches!(o.now, OnNow::Moving { files: 1, .. }))
    });
    film
}

fn long(t: &Two, id: CommandId) {
    std::thread::sleep(IDLE + Duration::from_millis(700));
    assert!(t.a.state().ongoing(id).is_some(), "{:#?}", t.printed(id));
}

#[test]
fn a_change_waits_for_a_preview_that_stays_open() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = garden(da.path(), db.path());
    let id = idle(&t, Direction::Push);
    t.a.act(Action::Prepare(t.ask(Direction::Pull)));
    wait(&t.a, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    save(&t.here.join("plan.md"), "two");
    is(&t, id, OnNow::GivesWay);
    long(&t, id);
    assert_eq!(read(&t.there.join("plan.md")), "one");
    t.a.act(Action::DismissTransfer);
    arrives(&t.there.join("plan.md"), "two");
    // Nothing changes from here on.
    t.over(id);
    let last = "Stopped by itself: nothing changed for 15 minutes.";
    assert_eq!(*t.printed(id).last().unwrap(), last);
}

/// What changed on a computer that is off nobody can tell here.
#[test]
fn one_that_ends_while_the_other_computer_is_off_says_what_it_knows() {
    for (direction, changed, last) in [
        (Direction::Push, "nothing changed for 15 minutes", "here"),
        (
            Direction::Pull,
            "no change came from {b} for 15 minutes",
            "on {b}",
        ),
    ] {
        let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let t = garden(da.path(), db.path());
        let id = idle(&t, direction);
        t.door.close();
        t.over(id);
        let printed = t.printed(id);
        let named = |text: &str| text.replace("{b}", &t.b_name());
        let end = format!("Stopped by itself: {}.", named(changed));
        assert_eq!(*printed.last().unwrap(), end);
        // Of its own folder it knows that nothing did.
        let never = format!("Nothing that changed {} in the last", named(last));
        let told = printed.iter().any(|l| l.starts_with(&never));
        assert_eq!(told, direction == Direction::Pull, "{printed:#?}");
    }
}

/// It isn't told of what changes while this computer sleeps, and wakes to a
/// time that is long up.
#[test]
fn it_looks_once_more_before_it_ends() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = garden(da.path(), db.path());
    let id = idle(&t, Direction::Pull);
    // B tells of it, and is heard only after that.
    t.door.answers_late(2 * IDLE.as_millis() as u64);
    save(&t.there.join("plan.md"), "theirs");
    std::thread::sleep(IDLE);
    t.door.answers_late(0);
    arrives(&t.here.join("plan.md"), "theirs");
    assert!(t.a.state().ongoing(id).is_some(), "{:#?}", t.printed(id));
}

/// So many files that the other computer's list of them is told from all else
/// that it answers, which `LIST` bytes of it are.
fn many() -> Vec<String> {
    (0..800).map(|n| format!("notes/{n:0>60}.md")).collect()
}

const LIST: u64 = 48_000;

/// Of two folders it has read the first one, and waits for the other
/// computer's list of the second, when a file in the first is saved.
#[test]
fn a_save_during_its_last_look_goes() {
    let long = many();
    let mut files: Vec<(&str, &str)> = long.iter().map(|name| (&**name, "x")).collect();
    files.push(("plan.md", "one"));
    for way in [Direction::Push, Direction::Pull] {
        let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (t, _) = with_photos(&da, &db, &files, pace());
        let (from, to) = match way {
            Direction::Push => (&t.here, &t.there),
            Direction::Pull => (&t.there, &t.here),
        };
        let id = idle(&t, way);
        std::thread::sleep(IDLE - Duration::from_millis(900));
        let before = t.door.answered();
        t.door.answers_late(700);
        until("the list of the first folder", || {
            t.door.answered() > before + LIST
        });
        std::thread::sleep(Duration::from_millis(150));
        save(&from.join("plan.md"), "two");
        t.door.answers_late(0);
        until("it to arrive or to end", || {
            let on = t.a.state().ongoing(id).is_some();
            assert!(on, "{way:?}: {:#?}", t.printed(id));
            read(&to.join("plan.md")) == "two"
        });
    }
}

/// Its last look waits for its turn behind a preview meanwhile.
#[test]
fn one_that_was_about_to_end_goes_on_with_more_time() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = garden(da.path(), db.path());
    let id = idle(&t, Direction::Push);
    t.a.act(Action::Prepare(t.ask(Direction::Pull)));
    is(&t, id, OnNow::GivesWay);
    let set = Continuous {
        direction: Direction::Push,
        with: Some(t.b_id),
        stops: Stops::Never,
    };
    let edit = Action::ContinuousCommand(t.web, Some(id), set, String::new());
    t.a.act(edit);
    t.a.settle();
    t.a.act(Action::DismissTransfer);
    // It says that nothing keeps it any more.
    t.waits(id);
    std::thread::sleep(IDLE);
    save(&t.here.join("plan.md"), "two");
    arrives(&t.there.join("plan.md"), "two");
}

/// Its last look found nothing, and it listens for a moment more. The time
/// that it gets then has a last look of its own.
#[test]
fn with_more_time_after_its_last_look_it_takes_another_one() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let long = many();
    let files: Vec<(&str, &str)> = long.iter().map(|name| (&**name, "x")).collect();
    // For about as long it listens: time enough for the edit below also
    // where a busy computer takes seconds to get to it.
    let often = Duration::from_secs(6);
    let t = two_with(
        da.path(),
        db.path(),
        &files,
        ContinuousPace { often, ..pace() },
    );
    let id = idle(&t, Direction::Push);
    std::thread::sleep(IDLE - Duration::from_millis(900));
    let before = t.door.answered();
    until("its last look", || t.door.answered() > before + LIST);
    std::thread::sleep(Duration::from_millis(300));
    let set = Continuous {
        direction: Direction::Push,
        with: Some(t.b_id),
        stops: Stops::Idle(20),
    };
    let edit = Action::ContinuousCommand(t.web, Some(id), set, String::new());
    t.a.act(edit);
    t.a.settle();
    let looked = t.door.answered();
    assert!(t.a.state().ongoing(id).is_some(), "{:#?}", t.printed(id));
    t.over(id);
    let since = t.door.answered() - looked;
    assert!(since > LIST, "no look at the end: {since} bytes since");
}

/// A program goes over a file all the time, and nothing of it changes that
/// would go. Each time that is heard of, a look finds nothing.
#[cfg(unix)]
#[test]
fn one_whose_files_are_only_touched_ends_all_the_same() {
    use std::os::unix::fs::PermissionsExt;
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = garden(da.path(), db.path());
    let id = idle(&t, Direction::Push);
    let plan = t.here.join("plan.md");
    until("it to end", || {
        for mode in [0o600, 0o644] {
            let mode = std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(&plan, mode).unwrap();
        }
        t.a.state().ongoing(id).is_none()
    });
    let printed = t.printed(id);
    let end = "Stopped by itself: nothing changed for 15 minutes.";
    assert!(printed.iter().any(|l| l == end), "{printed:#?}");
}

#[test]
fn a_change_waits_for_another_one_that_takes_long() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = garden(da.path(), db.path());
    let push = t.on(Direction::Push);
    let pull = idle(&t, Direction::Pull);
    film(&t, push);
    save(&t.there.join("plan.md"), "theirs");
    is(&t, pull, OnNow::Queues);
    long(&t, pull);
    t.door.slow(0);
    arrives(&t.here.join("plan.md"), "theirs");
}

/// It goes on once the connection is back, or the transfer in the window is
/// through.
#[test]
fn a_file_goes_on_that_took_longer_than_that_and_broke_off() {
    for by_window in [false, true] {
        let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let t = garden(da.path(), db.path());
        let id = idle(&t, Direction::Push);
        let film = film(&t, id);
        long(&t, id);
        if by_window {
            t.a.act(Action::Prepare(t.ask(Direction::Pull)));
            wait(&t.a, "the preview", |s| {
                matches!(s.transfer, TransferState::Ready(_))
            });
            t.a.act(Action::DismissTransfer);
        } else {
            t.door.close();
            t.door.open();
        }
        t.door.slow(0);
        let there = t.there.join("film.bin");
        until("it to arrive or to end", || {
            let on = t.a.state().ongoing(id).is_some();
            assert!(on, "{:#?}", t.printed(id));
            std::fs::read(&there).is_ok_and(|b| b == film.as_bytes())
        });
    }
}
