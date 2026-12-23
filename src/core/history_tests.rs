use super::super::OUTPUT_CAP;
use super::super::run_output::PER_RUN;
use super::*;

#[test]
fn rows_are_independent_and_old_snapshots_do_not_change() {
    let (p, c, peer) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let (here, there) = (Row::Here(c), Row::There(peer, c));
    let mut h = History::default();
    let mut run = PastRun::new(p, there, "You".into());
    let id = run.id;
    run.parameter("INPUT_NOTE", "private words");
    run.parameter("INPUT_BIG", &"x".repeat(BYTES));
    h.start(run);
    assert!(!format!("{h:?}").contains("private words"));
    let old = h.clone();
    h.finish(id, Outcome::Failed);
    assert_eq!(
        old.recent(p, there).next().unwrap().outcome,
        Outcome::Running
    );
    let r = h.recent(p, there).next().unwrap();
    assert_eq!(r.outcome, Outcome::Failed);
    assert!(r.truncated);
    assert_eq!(r.parameters.len(), 1);
    for i in 0..=PER_COMMAND {
        h.start(PastRun::new(p, here, i.to_string()));
    }
    let all: Vec<_> = h.recent(p, here).collect();
    assert_eq!(all.len(), PER_COMMAND);
    assert_eq!(all[0].source, PER_COMMAND.to_string());
    assert_eq!(all.last().unwrap().source, "1");
    h.clear(p, here);
    h.finish(id, Outcome::Completed);
    assert!(h.recent(p, here).next().is_none());
    assert_eq!(h.recent(p, there).count(), 1);
    h.forget(peer);
    assert!(h.recent(p, there).next().is_none());
}

#[test]
fn the_session_is_bounded_even_with_many_commands() {
    let mut h = History::default();
    for _ in 0..=RUNS {
        h.start(PastRun::new(
            Uuid::nil(),
            Row::Here(Uuid::new_v4()),
            "You".into(),
        ));
    }
    assert_eq!(h.runs.len(), RUNS);
}

/// What another computer did by a grant is told of once it is over.
#[test]
fn runs_are_listed_by_when_they_began_whenever_they_are_told_of() {
    let mut h = History::default();
    let row = Row::Here(Uuid::new_v4());
    for (source, at_ms) in [("first", 100), ("third", 300), ("second", 200)] {
        let mut run = PastRun::new(Uuid::nil(), row, source.into());
        run.at_ms = at_ms;
        h.start(run);
    }
    let listed = h.recent(Uuid::nil(), row).map(|r| r.source.as_str());
    assert_eq!(listed.collect::<Vec<_>>(), ["third", "second", "first"]);
}

/// It started before all the others and goes on, as a server or a long
/// chain does, so that its end and its output still have a place to go.
#[test]
fn a_run_still_going_stays_listed_however_many_come_after_it() {
    let mut h = History::default();
    let (server, row) = started(&mut h, Outcome::Running);
    for _ in 0..RUNS {
        started(&mut h, Outcome::Exited(0));
    }
    assert_eq!(h.runs.len(), RUNS);
    print(&mut h, server, "still here");
    assert_eq!(texts(&h, row), ["still here"]);

    // The same command's own runs, which a program can ask for at once.
    for _ in 0..PER_COMMAND {
        h.start(PastRun::new(Uuid::nil(), row, "You".into()));
        let newest = h.runs[0].id;
        h.finish(newest, Outcome::Exited(0));
    }
    assert_eq!(h.recent(Uuid::nil(), row).count(), PER_COMMAND);
    let oldest = h.recent(Uuid::nil(), row).last().unwrap();
    assert_eq!((oldest.id, oldest.outcome), (server, Outcome::Running));
}

/// A run of a command of its own, in `h` from now on.
fn started(h: &mut History, outcome: Outcome) -> (Uuid, Row) {
    let row = Row::Here(Uuid::new_v4());
    let run = PastRun::new(Uuid::nil(), row, "You".into());
    let id = run.id;
    h.start(run);
    h.finish(id, outcome);
    (id, row)
}

fn print(h: &mut History, id: Uuid, text: &str) {
    h.print(id, &OutputLine::new(false, text), false);
}

fn output(h: &History, row: Row) -> RunOutput {
    h.recent(Uuid::nil(), row).next().unwrap().output.clone()
}

fn texts(h: &History, row: Row) -> Vec<String> {
    output(h, row).lines().map(|l| l.text.clone()).collect()
}

#[test]
fn a_run_keeps_what_it_printed_until_it_is_cleared() {
    let mut h = History::default();
    let (id, row) = started(&mut h, Outcome::Running);
    let (other, elsewhere) = started(&mut h, Outcome::Running);
    print(&mut h, id, "one");
    let old = h.clone();
    h.print(id, &OutputLine::new(true, "two"), false);
    print(&mut h, other, "of the other");
    // A window that is drawing goes on with what it had.
    assert_eq!(texts(&old, row), ["one"]);
    assert_eq!(texts(&h, row), ["one", "two"]);
    let errors: Vec<bool> = output(&h, row).lines().map(|l| l.stderr).collect();
    assert_eq!(errors, [false, true]);
    assert!(!format!("{h:?}").contains("two"));

    h.clear(Uuid::nil(), row);
    // It goes on, and nothing of it is kept any more.
    print(&mut h, id, "three");
    h.finish(id, Outcome::Exited(0));
    assert!(h.recent(Uuid::nil(), row).next().is_none());
    assert_eq!(texts(&h, elsewhere), ["of the other"]);
    assert_eq!(h.printed, output(&h, elsewhere).bytes());
}

/// A prompt comes without a line end, and what is printed after it stands
/// beside it.
#[test]
fn a_line_that_came_in_pieces_is_one_line() {
    let mut h = History::default();
    let (id, row) = started(&mut h, Outcome::Running);
    print(&mut h, id, "Name");
    h.print(id, &OutputLine::new(false, "? "), true);
    h.print(id, &OutputLine::new(false, "ok"), true);
    // The error output has lines of its own.
    h.print(id, &OutputLine::new(true, "late"), true);
    assert_eq!(texts(&h, row), ["Name? ok", "late"]);
    let line = "x".repeat(crate::commands::MAX_LINE);
    print(&mut h, id, &line);
    h.print(id, &OutputLine::new(false, "y"), true);
    assert_eq!(texts(&h, row)[2..], [line, "y".into()]);
}

#[test]
fn a_run_keeps_the_end_of_a_long_output_and_says_so() {
    let mut h = History::default();
    let (id, row) = started(&mut h, Outcome::Running);
    for n in 0..OUTPUT_CAP {
        print(&mut h, id, &n.to_string());
    }
    assert!(!output(&h, row).cut());
    print(&mut h, id, "last");
    let kept = texts(&h, row);
    assert_eq!((kept.len(), kept[0].as_str()), (OUTPUT_CAP, "1"));
    assert_eq!(kept.last().unwrap(), "last");
    assert!(output(&h, row).cut());

    // Few lines, and long ones.
    let (id, row) = started(&mut h, Outcome::Running);
    let long = "x".repeat(60_000);
    for n in 0..100 {
        print(&mut h, id, &format!("{n} {long}"));
    }
    let kept = texts(&h, row);
    assert!((10..20).contains(&kept.len()), "{}", kept.len());
    assert!(kept.last().unwrap().starts_with("99 "));
    assert!(output(&h, row).cut());
    assert!(output(&h, row).bytes() <= PER_RUN);
}

#[test]
fn the_output_of_the_oldest_runs_goes_once_all_of_it_is_too_much() {
    let mut h = History::default();
    // It started first, and goes on printing.
    let (server, serves) = started(&mut h, Outcome::Running);
    print(&mut h, server, "listening");
    let line = "x".repeat(60_000);
    let full: Vec<Row> = (0..20)
        .map(|_| {
            let (id, row) = started(&mut h, Outcome::Exited(0));
            for _ in 0..17 {
                print(&mut h, id, &line);
            }
            row
        })
        .collect();
    assert!(h.printed <= TOTAL, "{}", h.printed);
    assert_eq!(texts(&h, serves), ["listening"]);
    // Whole runs of it, from the oldest on, and each of them says so.
    let gone: Vec<bool> = full.iter().map(|row| output(&h, *row).is_empty()).collect();
    let first = gone.iter().position(|gone| !gone).unwrap();
    assert!((3..8).contains(&first), "{gone:?}");
    assert!(gone[first..].iter().all(|gone| !gone), "{gone:?}");
    for (row, gone) in full.iter().zip(&gone) {
        assert_eq!(output(&h, *row).cut(), *gone);
    }
    // The entries stay, and room is counted by what is left.
    assert_eq!(h.runs.len(), 21);
    let left: usize = h.runs.iter().map(|r| r.output.bytes()).sum();
    assert_eq!(h.printed, left);
    for row in full {
        h.clear(Uuid::nil(), row);
    }
    assert_eq!(h.printed, output(&h, serves).bytes());
}

/// A run leaves the list for newer ones, and its output with it.
#[test]
fn a_run_that_left_the_list_takes_no_room() {
    let mut h = History::default();
    let row = Row::Here(Uuid::new_v4());
    for _ in 0..PER_COMMAND + 5 {
        let run = PastRun::new(Uuid::nil(), row, "You".into());
        let id = run.id;
        h.start(run);
        print(&mut h, id, "same words");
    }
    assert_eq!(h.printed, PER_COMMAND * output(&h, row).bytes());
    let peer = Uuid::new_v4();
    let run = PastRun::new(Uuid::nil(), Row::There(peer, Uuid::nil()), "You".into());
    let id = run.id;
    h.start(run);
    print(&mut h, id, "of a computer that is unpaired");
    h.forget(peer);
    assert_eq!(h.printed, PER_COMMAND * output(&h, row).bytes());
}
