//! What is told of files that can't go. `tests/core/continuous*.rs` has the
//! same with two computers, where nobody can say how often one fails.

use super::*;
use crate::core::continuous::words::End;
use crate::core::tests::Fixture;
use crate::core::{ActivityKind, PastRun, RunStatus};
use crate::model::Direction;
use crate::model::groups::Row;
use crate::net::Place;
use crate::transfer::changed::Edit;
use crate::transfer::check::Found;
use crate::transfer::continuous::{There, Unheld, Went};
use crate::transfer::{Failure, LeftOut, Summary};

pub(super) const COMMAND: Uuid = Uuid::from_u128(3);

pub(super) fn push(f: &Fixture) -> Report {
    let what = What {
        command: COMMAND,
        project: Uuid::from_u128(1),
        peer: Uuid::from_u128(2),
        direction: Direction::Push,
    };
    let ui = &f.core.core.ui;
    let run = CommandRun::started(None);
    run.clock.start();
    let past = PastRun::new(what.project, Row::Here(COMMAND), "You".into());
    let record = past.track(ui, &run.clock);
    Report::new(Uuid::from_u128(9), what, ui.clone(), record, run)
}

pub(super) fn facts() -> Facts {
    Facts {
        project: "garden".into(),
        peer: "Laptop".into(),
        places: Vec::new(),
        rules: Default::default(),
        stops: Default::default(),
    }
}

/// A pass that moved `went` and couldn't move `failed`, each with a reason.
pub(super) fn pass(went: &[&str], failed: &[(&str, &str)]) -> Passed {
    let went = went.iter().map(|rel| Went {
        folder: Uuid::nil(),
        place: None,
        rel: rel.to_string(),
        edit: Edit::Changed,
        files: 1,
    });
    let failures = failed.iter().map(|(rel, why)| Failure {
        folder: "garden".into(),
        rel: rel.to_string(),
        why: why.to_string(),
        place: Place::Here,
        part_gone: false,
    });
    Passed {
        went: went.collect(),
        summary: Summary {
            failures: failures.collect(),
            ..Default::default()
        },
        left: Vec::new(),
        clashes: Vec::new(),
        left_more: false,
        unheld: Vec::new(),
        covers: Vec::new(),
        left_out: Vec::new(),
        away: false,
        found: Found::Same,
        listing: Default::default(),
        in_part: false,
        gone: Vec::new(),
        there: Some(There {
            seen: 0,
            slow: false,
        }),
        looked: Default::default(),
        took: Default::default(),
    }
}

/// What it printed, without the times.
pub(super) fn printed(f: &Fixture) -> Vec<String> {
    let s = f.core.state();
    let lines = s.command_runs[&COMMAND].lines.iter();
    let text = lines.map(|l| l.text.split_once("  ").unwrap().1.to_owned());
    text.collect()
}

fn stuck(f: &Fixture) -> u64 {
    f.core.state().ongoing(COMMAND).unwrap().stuck
}

/// A program saves through a file beside it, which is gone again before it
/// is read, or has the file open for a moment.
#[test]
fn a_file_that_fails_once_is_not_told_of() {
    let f = Fixture::new();
    let mut r = push(&f);
    r.passed(&facts(), &pass(&["b.md"], &[("plan.md~", "It is gone.")]));
    assert_eq!(stuck(&f), 0);
    r.passed(&facts(), &pass(&["plan.md"], &[("b.md", "It is in use.")]));
    r.passed(&facts(), &pass(&["b.md"], &[]));
    assert_eq!(stuck(&f), 0);
    r.ended(&facts(), &End::Stopped, None);
    let all = [
        "Pushed b.md.",
        "Pushed plan.md.",
        "Pushed b.md.",
        "Stopped.",
    ];
    assert_eq!(printed(&f), all);
    assert_eq!(f.last_activity().kind, ActivityKind::Info);
}

#[test]
fn one_that_goes_on_failing_is_told_of_once_for_each_reason() {
    let f = Fixture::new();
    let mut r = push(&f);
    let fails = |why| pass(&[], &[("plan.md", why)]);
    for why in ["In use.", "In use.", "In use.", "No room.", "No room."] {
        r.passed(&facts(), &fails(why));
    }
    assert_eq!(stuck(&f), 1);
    let told = |why| {
        format!("Couldn't push plan.md: {why} This happened on this computer. It is tried again.")
    };
    assert_eq!(printed(&f), [told("In use."), told("No room.")]);
    r.passed(&facts(), &pass(&["plan.md"], &[]));
    assert_eq!(stuck(&f), 0);
}

#[test]
fn a_folder_that_is_away_is_told_of_each_time_and_where_all_that_is_on_shows() {
    let f = Fixture::new();
    let mut r = push(&f);
    let of_web = |went| {
        let mut p = pass(went, &[]);
        p.covers = vec!["web".into()];
        p
    };
    let away = || {
        let mut p = pass(&[], &[]);
        let (name, reason) = ("web".into(), "`web` has no files.".into());
        p.left_out = vec![LeftOut { name, reason }];
        p.away = true;
        p
    };
    let now = || f.core.state().ongoing(COMMAND).unwrap().now;
    for _ in 0..3 {
        r.passed(&facts(), &away());
    }
    assert_eq!(now(), OnNow::Away);
    r.passed(&facts(), &of_web(&["plan.md"]));
    r.passed(&facts(), &of_web(&[]));
    assert_eq!(now(), OnNow::Waiting);
    r.passed(&facts(), &away());
    // Its user takes it out of the project, which has others.
    r.passed(&facts(), &pass(&[], &[]));
    let gone = "Left out web: web has no files.";
    let back = "web is no longer left out.";
    assert_eq!(printed(&f), [gone, back, "Pushed plan.md.", gone]);
}

#[test]
fn a_name_that_a_disk_cannot_hold_is_told_of_once_with_why() {
    let f = Fixture::new();
    let mut r = push(&f);
    let name = |path: &str, sent| Unheld {
        path: path.into(),
        sent,
        why: format!("`{path}` can't be there."),
    };
    let mut p = pass(&[], &[]);
    p.unheld = vec![name("a.md", true), name("b.md", false)];
    r.passed(&facts(), &p);
    r.passed(&facts(), &p);
    let first = [
        "Couldn't push a.md: \"a.md\" can't be there.",
        "b.md stays on Laptop: \"b.md\" can't be there.",
        "Nothing to push yet. What changes here goes to Laptop from now on.",
    ];
    assert_eq!(printed(&f), first);
    // It isn't tried again, and nothing its user has to look at.
    assert_eq!(stuck(&f), 0);
    assert!(!f.core.state().ongoing(COMMAND).unwrap().needs_a_look());
    // Of many, the preview has the rest. One more would take as much room.
    p.unheld = (0..9).map(|n| name(&format!("{n}"), n < 5)).collect();
    r.passed(&facts(), &p);
    let said = printed(&f);
    assert_eq!(said.len(), 3 + 4 + 4, "{said:#?}");
    let more = "2 other names couldn't go either. A push's preview has them, with why.";
    assert_eq!(said[6], more);
    assert!(said[10].starts_with("8 stays on Laptop: "), "{said:#?}");
}

/// Told of or not, its user has to know that it isn't there.
#[test]
fn what_did_not_go_is_told_of_at_the_end() {
    let f = Fixture::new();
    let mut r = push(&f);
    r.passed(&facts(), &pass(&["b.md"], &[("plan.md", "In use.")]));
    r.ended(&facts(), &End::Stopped, None);
    let all = [
        "Pushed b.md.",
        "plan.md couldn't be pushed. It goes the next time this runs.",
        "Stopped.",
    ];
    assert_eq!(printed(&f), all);
    let said = f.last_activity();
    assert_eq!(said.kind, ActivityKind::Warn);
    let end = "It sent 1 file in 1 push. 1 file couldn't be pushed.";
    assert!(said.text.ends_with(end), "{}", said.text);
    let row = row(&f);
    assert!(row.words.ends_with(" before all of it went"), "{row:?}");
    assert!(row.look);
}

fn row(f: &Fixture) -> crate::core::HowOn {
    let run = f.core.state().command_runs[&COMMAND].clone();
    assert_eq!(run.status, RunStatus::Exited(None));
    run.state.unwrap()
}

/// "Nothing changed" would be all that was said of a change that waited for
/// a computer that is off.
#[test]
fn changes_that_waited_up_to_the_end_are_told_of() {
    let quarter = End::Idle(std::time::Duration::from_secs(900));
    let over = |waits, bar: &dyn Fn(&mut Report)| {
        let f = Fixture::new();
        let mut r = push(&f);
        // What changed since it looked counts, not since it was through.
        let p = Passed {
            took: std::time::Duration::from_secs(130),
            ..pass(&["b.md"], &[])
        };
        r.passed(&facts(), &p);
        bar(&mut r);
        let waits = r.barred.filter(|_| waits);
        r.ended(&facts(), &quarter, waits);
        let said = f.last_activity();
        (printed(&f).split_off(1), said.kind, said.text, row(&f))
    };
    let off = |r: &mut Report| r.offline(&facts());
    let (said, kind, text, row) = over(true, &off);
    let never = "Nothing that changed here in the last 3 minutes went to Laptop, as it couldn't \
                 be reached.";
    assert_eq!(said[1], format!("{never} It goes the next time this runs."));
    assert_eq!(
        said[2],
        "Stopped by itself: nothing changed for 15 minutes."
    );
    assert_eq!(kind, ActivityKind::Warn);
    let end = format!("nothing changed for 15 minutes. It sent 1 file in 1 push. {never}");
    assert!(text.ends_with(&end), "{text}");
    assert!(row.look && row.words.ends_with(" before all of it went"));

    let fails = |r: &mut Report| r.trouble("The disk is full.");
    let (said, ..) = over(true, &fails);
    let never = "Nothing that changed here in the last 3 minutes went to Laptop, as the last \
                 pushes failed.";
    assert!(said[1].starts_with(never), "{said:?}");

    // It sent some of it before the other computer went to sleep.
    let cut = |r: &mut Report| {
        r.broke(Part::default());
        r.offline(&facts());
    };
    let (said, kind, ..) = over(true, &cut);
    assert!(said[1].starts_with("The last push was cut short."));
    assert!(said[2].starts_with("Nothing else that changed here "));
    assert_eq!(kind, ActivityKind::Warn);

    // It is back, and no pass has looked since.
    let back = |r: &mut Report| {
        r.offline(&facts());
        r.back(&facts());
    };
    let (said, ..) = over(true, &back);
    let end = " may not have gone to Laptop, as it was stopped before that. It goes the next time \
               this runs.";
    assert!(said[2].ends_with(end), "{said:?}");

    // Nothing changed since, or all of it went once it was back.
    let through = |r: &mut Report| {
        back(r);
        r.passed(&facts(), &pass(&[], &[]));
    };
    for (waits, bar) in [(false, &off as &dyn Fn(&mut Report)), (true, &through)] {
        let (said, kind, _, row) = over(waits, bar);
        assert!(!said.iter().any(|l| l.contains("went to")), "{said:?}");
        assert_eq!((kind, row.look), (ActivityKind::Info, false));
    }
}

#[test]
fn an_older_version_there_is_told_of_once() {
    let f = Fixture::new();
    let mut r = push(&f);
    let mut p = pass(&["b.md"], &[]);
    p.there = None;
    r.passed(&facts(), &p);
    r.passed(&facts(), &p);
    let said = printed(&f);
    assert!(said[0].starts_with("Laptop has an older version of Project Transfer: "));
    assert_eq!(said[1..], ["Pushed b.md.", "Pushed b.md."]);
}
