//! What a run printed stays with its place in the history: of a command
//! run by itself, of a chain and of each time a step of it ran.

use super::chains::{done, run, save, setup};
use super::times::{command, past, start};
use super::*;
use crate::chain::testing::{chain, step};
use crate::chain::{Args, Until};

fn texts(run: &PastRun) -> Vec<String> {
    run.output.lines().map(|l| l.text.clone()).collect()
}

/// The lines of one of its two outputs. Which of them comes first is up to
/// the system.
fn of(run: &PastRun, stderr: bool) -> Vec<&str> {
    let lines = run.output.lines().filter(|l| l.stderr == stderr);
    lines.map(|l| l.text.as_str()).collect()
}

#[test]
fn a_run_leaves_what_it_printed_in_the_history() {
    let both = if cfg!(windows) {
        "echo one; [Console]::Error.WriteLine('wrong'); echo two; exit 3"
    } else {
        "echo one; echo wrong >&2; echo two; exit 3"
    };
    let (f, p, c) = command(both);
    start(&f, p, &c);
    assert_eq!(done(&f, c.id), RunStatus::Exited(Some(3)));
    let kept = &past(&f, p, c.id)[0];
    assert_eq!(of(kept, false), ["one", "two"]);
    assert_eq!(of(kept, true), ["wrong"]);
    // Another run has an output of its own.
    start(&f, p, &c);
    wait_until(&f.core, "the second run to end", |s| {
        let mut runs = s.history.recent(p, crate::model::groups::Row::Here(c.id));
        runs.next()
            .is_some_and(|r| r.id != kept.id && r.outcome == Outcome::Exited(3))
    });
    let both = past(&f, p, c.id);
    assert_eq!(both.len(), 2);
    assert!(both.iter().all(|r| r.output.lines().count() == 3));
}

#[test]
fn a_run_still_going_has_what_it_printed_so_far() {
    // The prompt has no line end, and its answer comes a while later.
    let waits = if cfg!(windows) {
        "[Console]::Write('Ready? '); Start-Sleep -Milliseconds 500; echo yes; Start-Sleep 60"
    } else {
        "printf 'Ready? '; sleep 0.5; echo yes; exec sleep 60"
    };
    let (f, p, c) = command(waits);
    start(&f, p, &c);
    let row = crate::model::groups::Row::Here(c.id);
    wait_until(&f.core, "the command to print", |s| {
        let run = s.history.recent(p, row).next();
        run.is_some_and(|r| r.output.lines().any(|l| l.text.ends_with("yes")))
    });
    let kept = &past(&f, p, c.id)[0];
    assert_eq!(kept.outcome, Outcome::Running);
    assert_eq!(texts(kept), ["Ready? yes"]);
    // Cleared, it leaves nothing, whatever it says after that.
    f.act(Action::ClearHistory(p, row));
    f.act(Action::StopCommand(c.id));
    assert_eq!(done(&f, c.id), RunStatus::Exited(None));
    assert!(past(&f, p, c.id).is_empty());
}

/// The entry says only that it failed.
#[test]
fn a_run_that_could_not_start_leaves_the_reason() {
    let (f, p, c) = command("echo here");
    std::fs::remove_dir_all(f.folder("app")).unwrap();
    start(&f, p, &c);
    let shown = f.core.state().command_runs[&c.id].status.clone();
    let RunStatus::Failed(why) = shown else {
        panic!("it ran: {shown:?}");
    };
    let kept = &past(&f, p, c.id)[0];
    assert_eq!(of(kept, true), [why]);
}

/// Once: the line that says how the step went has the reason already.
#[test]
fn a_chain_leaves_the_reason_it_failed_for() {
    let (f, p) = setup(&["echo built"]);
    let id = p.commands[0].id;
    let c = save(&f, &p, chain([step(id)]));
    std::fs::remove_dir_all(f.folder("app")).unwrap();
    f.act(run(&p, &c, vec![Args::default()]));
    let RunStatus::Failed(why) = done(&f, c.id) else {
        panic!("it ran");
    };
    assert_eq!(of(&past(&f, p.id, c.id)[0], true), [why]);
    assert!(past(&f, p.id, id).is_empty(), "the step never ran");
}

#[test]
fn a_chain_keeps_all_of_it_and_each_try_of_a_step_its_own() {
    // It passes once the folder has the file, which its first run makes.
    let look = if cfg!(windows) {
        "echo looking; if (Test-Path seen) { exit 0 }; echo x > seen; exit 1"
    } else {
        "echo looking; [ -e seen ] || { : > seen; exit 1; }"
    };
    let (f, p) = setup(&["echo built", look]);
    let ids: Vec<_> = p.commands.iter().map(|c| c.id).collect();
    let steps = [step(ids[0]), step(ids[1]).times(Until::Passes, 3)];
    let c = save(&f, &p, chain(steps));
    f.act(run(&p, &c, vec![Args::default(); 2]));
    assert_eq!(done(&f, c.id), RunStatus::Exited(Some(0)));

    let shown = f.core.state().command_runs[&c.id].clone();
    let shown: Vec<_> = shown.lines.iter().map(|l| l.text.clone()).collect();
    let whole = &past(&f, p.id, c.id)[0];
    assert_eq!(texts(whole), shown);
    assert_eq!(shown.iter().filter(|l| *l == "looking").count(), 2);
    // The chain's own words are no output of a step's.
    let built = past(&f, p.id, ids[0]);
    assert_eq!(built.iter().map(texts).collect::<Vec<_>>(), [["built"]]);
    let looked = past(&f, p.id, ids[1]);
    let outputs: Vec<_> = looked.iter().map(texts).collect();
    assert_eq!(outputs, [["looking"], ["looking"]]);
}
