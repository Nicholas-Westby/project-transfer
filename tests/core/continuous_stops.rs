//! Stop, on either computer, and what a pass had brought by then that was
//! cut short.

use crate::core_support::batch::read;
use crate::core_support::continuous::*;
use crate::core_support::wait;
use project_transfer::core::{Action, RunStatus};
use project_transfer::model::{CommandId, Direction};
use project_transfer::remote_commands::Stops;
use std::time::Duration;

#[test]
fn its_user_stops_it_here() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    let id = t.on(Direction::Push);
    save(&t.here.join("plan.md"), "two");
    arrives(&t.there.join("plan.md"), "two");
    t.settles(id);
    t.a.act(Action::StopCommand(id));
    let (status, state) = t.over(id);
    assert_eq!(status, RunStatus::Exited(None));
    assert!(state.unwrap().starts_with("Stopped at "));
    assert_eq!(t.printed(id).last().unwrap(), "Stopped.");
    wait(&t.b, "it to be over there", |s| s.continuous.is_empty());
    let (name, a) = (t.b_name(), t.a_name());
    let ours = activity(&t.a);
    let end = ours.last().unwrap();
    let said =
        format!("Stopped pushing `garden` to {name} as it changes. It sent 1 file in 1 push.");
    assert_eq!(without_doubt(end), said);
    // One line as it began, and one as it ended.
    let about = ours.iter().filter(|l| l.contains("as it changes"));
    assert_eq!(about.count(), 2, "{ours:#?}");
    wait(&t.b, "B to say so", |s| {
        let end =
            format!("{a} ended its continuous push of `garden`. It brought 1 file in 1 push.");
        s.activity.iter().any(|l| l.text == end)
    });
    // Nothing goes any more.
    save(&t.here.join("plan.md"), "three");
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(read(&t.there.join("plan.md")), "two");
    // It can be run again, and brings over what waited.
    t.run(id);
    arrives(&t.there.join("plan.md"), "three");
}

/// It can't be sure of that each time on a busy computer (`without_doubt`),
/// but it is once all went and the system told of nothing since.
#[test]
fn one_that_brought_everything_says_no_more_than_that() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    let id = t.command(Direction::Push, Stops::Never);
    let said = format!(
        "Stopped pushing `garden` to {} as it changes. It sent 1 file in 1 push.",
        t.b_name()
    );
    let sure = (0..9).any(|n| {
        t.run(id);
        t.waits(id);
        let text = format!("{n} more");
        save(&t.here.join("plan.md"), &text);
        arrives(&t.there.join("plan.md"), &text);
        t.settles(id);
        t.a.act(Action::StopCommand(id));
        t.over(id);
        activity(&t.a).last() == Some(&said)
    });
    assert!(sure, "{:#?}", activity(&t.a));
}

/// Two files, of which the second takes long: how it is once the first one
/// is there.
fn half_way(t: &Two, direction: Direction) -> CommandId {
    let id = t.on(direction);
    let (from, to) = match direction {
        Direction::Push => (&t.here, &t.there),
        Direction::Pull => (&t.there, &t.here),
    };
    match direction {
        Direction::Push => t.door.slow(40),
        Direction::Pull => t.door.answers_late(40),
    }
    // Both at once, or the first could go in a pass of its own while the
    // other is written.
    let aside = from.with_file_name("trip");
    save(&aside.join("a note.md"), "short");
    save(&aside.join("film.bin"), &film());
    std::fs::rename(aside, from.join("trip")).unwrap();
    arrives(&to.join("trip/a note.md"), "short");
    id
}

fn film() -> String {
    "0123456789abcdef".repeat(1 << 20)
}

/// What is said once the rest went, with what came before it.
const BOTH: &str = "Pushed trip/film.bin and trip/a note.md.";

#[test]
fn one_that_is_stopped_half_way_says_so_on_both() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    let id = half_way(&t, Direction::Push);
    t.a.act(Action::StopCommand(id));
    t.over(id);
    assert!(!t.there.join("trip/film.bin").exists());
    assert_eq!(
        t.printed(id),
        [
            &*t.nothing_yet(),
            "The last push was cut short after 1 file. The rest of it goes the next time this \
             runs.",
            "Stopped."
        ]
    );
    let end = "as it changes. Its first push was cut short after 1 file.";
    assert!(activity(&t.a).pop().unwrap().ends_with(end));
    let a = t.a_name();
    let there = format!("{a} ended its continuous push of `garden`. It brought 1 file in 1 push.");
    wait(&t.b, "B to count what came", |s| {
        s.activity.last().is_some_and(|l| l.text == there)
    });
    let inbox: Vec<_> = t.b.state().arrivals.iter().map(|a| a.files).collect();
    // The project's own transfer before it is the other one.
    assert_eq!(inbox, [1, 1]);
    // What is left goes once it runs again, which tells of that alone.
    t.door.slow(0);
    t.run(id);
    arrives(&t.there.join("trip/film.bin"), &film());
    t.waits(id);
    assert_eq!(t.printed(id), ["Pushed trip/film.bin."]);
}

/// Its user here stops it: nothing more is written, and what came by then
/// counts.
#[test]
fn the_other_user_can_stop_it_half_way_too() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    let id = half_way(&t, Direction::Push);
    let theirs = t.b.state().continuous[0].id;
    t.b.act(Action::StopTheirs(theirs));
    t.over(id);
    let a = t.a_name();
    let said = format!(
        "Stopped the continuous push of `garden` that {a} had on. It brought 1 file in 1 push."
    );
    assert!(activity(&t.b).contains(&said), "{:#?}", activity(&t.b));
    t.door.slow(0);
    std::thread::sleep(Duration::from_millis(400));
    assert!(!t.there.join("trip/film.bin").exists());
}

/// The connection goes in the middle of a pass. The next one names what that
/// one brought too.
#[test]
fn files_of_a_pass_that_broke_off_are_counted_by_the_next() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    let id = half_way(&t, Direction::Push);
    t.door.close();
    t.door.slow(0);
    std::thread::sleep(Duration::from_millis(100));
    t.door.open();
    arrives(&t.there.join("trip/film.bin"), &film());
    t.counts(id, 2);
    let pushed: Vec<String> = t.printed(id);
    let pushed = pushed.iter().filter(|l| l.starts_with("Pushed"));
    assert_eq!(pushed.collect::<Vec<_>>(), [BOTH]);
    let on = t.ongoing(id);
    assert_eq!((on.files, on.passes), (2, 1));
}

/// The other computer sent one of them for a pull whose end it never heard
/// of.
#[test]
fn a_pull_that_broke_off_counts_the_same_on_both() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    let id = half_way(&t, Direction::Pull);
    t.door.close();
    t.door.answers_late(0);
    std::thread::sleep(Duration::from_millis(100));
    t.door.open();
    arrives(&t.here.join("trip/film.bin"), &film());
    t.counts(id, 2);
    wait(&t.b, "B to count the same", |s| {
        let mut on = s.continuous.iter();
        on.any(|o| (o.files, o.passes) == (2, 1))
    });
}

/// What came before Stop is in the inbox, as after any pull.
#[test]
fn a_pull_that_is_stopped_half_way_says_what_came() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    let id = half_way(&t, Direction::Pull);
    t.a.act(Action::StopCommand(id));
    t.over(id);
    let end = "as it changes. Its first pull was cut short after 1 file.";
    assert!(activity(&t.a).pop().unwrap().ends_with(end));
    let inbox: Vec<_> = t.a.state().arrivals.iter().map(|a| a.files).collect();
    assert_eq!(inbox, [1]);
    assert!(!t.here.join("trip/film.bin").exists());
}

/// What came before Stop was told then. Run again, both count only what is
/// left, and so does the inbox.
fn half_way_and_again(way: Direction) {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    let id = t.on(way);
    let (from, to, gets) = match way {
        Direction::Push => (&t.here, &t.there, &t.b),
        Direction::Pull => (&t.there, &t.here, &t.a),
    };
    match way {
        Direction::Push => t.door.slow(40),
        Direction::Pull => t.door.answers_late(40),
    }
    let inbox = || -> u64 { gets.state().arrivals.iter().map(|a| a.files).sum() };
    let before = inbox();
    let aside = from.with_file_name("trip");
    for n in 0..5 {
        save(&aside.join(format!("a note {n}.md")), "short");
    }
    save(&aside.join("film.bin"), &film());
    std::fs::rename(aside, from.join("trip")).unwrap();
    for n in 0..5 {
        arrives(&to.join(format!("trip/a note {n}.md")), "short");
    }
    t.a.act(Action::StopCommand(id));
    t.over(id);
    wait(&t.b, "it to be over there", |s| s.continuous.is_empty());
    t.door.slow(0);
    t.door.answers_late(0);
    t.run(id);
    arrives(&to.join("trip/film.bin"), &film());
    t.counts(id, 1);
    wait(&t.b, "the other computer to count the same", |s| {
        s.continuous.first().is_some_and(|o| o.files == 1)
    });
    let printed = t.printed(id);
    assert!(
        printed.iter().any(|l| l.contains("trip/film.bin")),
        "{printed:#?}"
    );
    assert!(
        !printed.iter().any(|l| l.contains("a note")),
        "{printed:#?}"
    );
    assert_eq!(inbox() - before, 6);
}

#[test]
fn a_push_that_is_run_again_counts_what_it_brings_itself() {
    half_way_and_again(Direction::Push);
}

#[test]
fn a_pull_that_is_run_again_does_too() {
    half_way_and_again(Direction::Pull);
}

/// That the other computer began to watch its files is no change of them. Over
/// a slow connection it is heard of a while after the first look.
#[test]
fn a_pull_that_is_stopped_with_all_of_it_here_says_no_more() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    t.door.answers_late(400);
    let id = t.on(Direction::Pull);
    // It is by now, and the look that it is a reason for isn't through.
    std::thread::sleep(Duration::from_millis(2200));
    t.a.act(Action::StopCommand(id));
    t.over(id);
    let printed = t.printed(id);
    assert_eq!(printed.len(), 2, "{printed:#?}");
    assert!(
        printed[0].starts_with("Nothing to pull yet."),
        "{printed:#?}"
    );
    assert_eq!(printed[1], "Stopped.");
}

#[test]
fn the_other_user_stops_it_there() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one")]);
    for direction in [Direction::Push, Direction::Pull] {
        let id = t.on(direction);
        let theirs = t.b.state().continuous[0].clone();
        assert_eq!((theirs.peer, theirs.own()), (t.a_id, false));
        t.b.act(Action::StopTheirs(theirs.id));
        let (status, state) = t.over(id);
        let name = t.b_name();
        assert_eq!(status, RunStatus::Exited(None));
        let why = format!("it was stopped on {name}");
        assert!(state.as_ref().unwrap().ends_with(&why), "{state:?}");
        assert_eq!(*t.printed(id).last().unwrap(), format!("Stopped: {why}."));
        let ours = activity(&t.a).pop().unwrap();
        assert!(ours.contains(&why), "{ours}");
        assert!(t.b.state().continuous.is_empty());
    }
}
