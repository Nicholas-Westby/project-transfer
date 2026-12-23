//! How long this computer's own runs take: from when the command started
//! to when it ended, the same wherever the run shows.

use super::chains::{done, run, save, setup};
use super::*;
use crate::chain::testing::{chain, fails_when, step};
use crate::chain::{Args, Until};
use crate::command_text::CommandText;
use crate::commands::command_hash;
use crate::model::{Command, CommandId, ProjectId, groups::Row};

fn at_least(time: Option<Duration>, ms: u64) -> Duration {
    let time = time.expect("a time");
    assert!(time >= Duration::from_millis(ms), "{time:?}");
    time
}

/// What the history has of the runs of `id`, newest first.
pub(super) fn past(f: &Fixture, project: ProjectId, id: CommandId) -> Vec<PastRun> {
    let s = f.core.state();
    s.history.recent(project, Row::Here(id)).cloned().collect()
}

pub(super) fn command(line: &str) -> (Fixture, ProjectId, Command) {
    let (f, p) = setup(&[line]);
    (f, p.id, p.commands[0].clone())
}

pub(super) fn start(f: &Fixture, p: ProjectId, c: &Command) {
    let hash = Some(command_hash(c));
    f.act(Action::RunCommand(p, c.id, hash, vec![], vec![]));
}

#[test]
fn a_run_says_the_same_time_in_its_output_and_the_history() {
    let sleep = if cfg!(windows) {
        "Start-Sleep -Milliseconds 300; exit 3"
    } else {
        "sleep 0.3; exit 3"
    };
    let (f, p, c) = command(sleep);
    let began = Instant::now();
    start(&f, p, &c);
    assert_eq!(done(&f, c.id), RunStatus::Exited(Some(3)));
    let shown = f.core.state().command_runs[&c.id].clock.read();
    assert!(at_least(shown, 300) <= began.elapsed());
    assert_eq!(past(&f, p, c.id)[0].clock.read(), shown);
    // It is over, and stays at that.
    assert_eq!(past(&f, p, c.id)[0].clock.next_second(), None);
}

#[test]
fn a_stopped_run_took_until_then() {
    let sleep = if cfg!(windows) {
        "echo up; Start-Sleep 60"
    } else {
        "echo up; exec sleep 60"
    };
    let (f, p, c) = command(sleep);
    start(&f, p, &c);
    wait_until(&f.core, "the command to print", |s| {
        s.command_runs
            .get(&c.id)
            .is_some_and(|r| !r.lines.is_empty())
    });
    let so_far = f.core.state().command_runs[&c.id].clock.clone();
    assert!(so_far.next_second().is_some(), "it counts");
    let least = so_far.read().unwrap();
    f.act(Action::StopCommand(c.id));
    assert_eq!(done(&f, c.id), RunStatus::Exited(None));
    let clock = f.core.state().command_runs[&c.id].clock.clone();
    assert_eq!(clock.next_second(), None, "it still counts");
    let took = clock.read().unwrap();
    assert!(took >= least && took < Duration::from_secs(50), "{took:?}");
    assert_eq!(past(&f, p, c.id)[0].clock.read(), Some(took));
}

/// The waits between two tries are the chain's time. Each step has its own
/// clock, so what the history says of a step is that step's time.
#[test]
fn a_chain_and_its_steps_are_timed_apart() {
    let (f, p) = setup(&[&fails_when("-lt", 2)]);
    let look = p.commands[0].id;
    let mut again = step(look).times(Until::Passes, 5);
    again.repeat_mut().as_mut().unwrap().wait_s = 1;
    let c = save(&f, &p, chain([again]));
    f.act(run(&p, &c, vec![Args::default()]));
    assert_eq!(done(&f, c.id), RunStatus::Exited(Some(0)));
    let all = f.core.state().command_runs[&c.id].clock.read();
    assert_eq!(past(&f, p.id, c.id)[0].clock.read(), all);
    let looks = past(&f, p.id, look);
    assert_eq!(looks.len(), 2);
    let looked: Duration = looks.iter().map(|r| r.clock.read().unwrap()).sum();
    assert!(at_least(all, 1000) >= looked + Duration::from_secs(1));
}

/// Waits for the activity to say `line`, with the time that the run of `id`
/// took for `<time>`.
fn says(f: &Fixture, id: CommandId, line: &str) {
    let took = f.core.state().command_runs[&id].clock.read();
    let line = line.replace("<time>", &crate::units::run_time(took.expect("a time")));
    wait_until(&f.core, &line, |s| {
        s.activity.iter().any(|l| l.text == line)
    });
}

/// The bar at the bottom shows the last of these lines.
#[test]
fn the_activity_says_how_long_a_run_took() {
    let sleep = if cfg!(windows) {
        "echo up; Start-Sleep 60"
    } else {
        "echo up; exec sleep 60"
    };
    let (f, p) = setup(&["exit 3", "exit 0", sleep]);
    let [fails, passes, sleeps] = [0, 1, 2].map(|n| p.commands[n].id);
    start(&f, p.id, &p.commands[0]);
    done(&f, fails);
    says(&f, fails, "`Task 0` finished with exit code 3 in <time>.");

    let stop = |id: CommandId, line: &str| {
        wait_until(&f.core, "it to print", |s| {
            let run = s.command_runs.get(&id);
            run.is_some_and(|r| r.lines.iter().any(|l| l.text == "up"))
        });
        f.act(Action::StopCommand(id));
        done(&f, id);
        says(&f, id, line);
    };
    start(&f, p.id, &p.commands[2]);
    stop(sleeps, "`Task 2` was stopped after <time>.");

    let ran = |steps: &[CommandId]| {
        let c = save(&f, &p, chain(steps.iter().map(|id| step(*id))));
        f.act(run(&p, &c, vec![Args::default(); steps.len()]));
        c.id
    };
    let chain = ran(&[passes, passes]);
    done(&f, chain);
    says(&f, chain, "Chain `Test chain` passed in <time>.");
    f.act(Action::DeleteCommand(p.id, chain));
    let chain = ran(&[passes, fails]);
    done(&f, chain);
    let line = "Chain `Test chain` failed after <time>: a step didn't pass.";
    says(&f, chain, line);
    f.act(Action::DeleteCommand(p.id, chain));
    stop(
        ran(&[sleeps]),
        "Chain `Test chain` was stopped after <time>.",
    );
}

/// One that never started took no time, which isn't the same as 0 ms.
#[test]
fn a_run_that_could_not_start_has_no_time() {
    let (f, p, c) = command("echo here");
    std::fs::remove_dir_all(f.folder("app")).unwrap();
    start(&f, p, &c);
    let shown = f.core.state().command_runs[&c.id].clone();
    assert!(matches!(shown.status, RunStatus::Failed(_)), "{shown:?}");
    assert_eq!(shown.clock.read(), None);
    let kept = past(&f, p, c.id);
    assert_eq!((kept.len(), kept[0].outcome), (1, Outcome::Failed));
    assert_eq!(kept[0].clock.read(), None);
}

/// Its files are copied in first, which is no time of the command's.
#[test]
fn a_run_with_files_counts_from_when_the_command_starts() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    let show = if cfg!(windows) { "Get-Content" } else { "cat" };
    let text = CommandText::new("Show", format!("{show} \"$INPUT_NOTES\""));
    let text = text.typed(vec![crate::input_types::TypedInput {
        var: "INPUT_NOTES".into(),
        kind: crate::input_types::InputType::builtin("file"),
    }]);
    f.act(Action::AddCommand(p.id, text));
    let c = f.project().commands[0].clone();
    let notes = f.dir.path().join("notes.txt");
    std::fs::write(&notes, "beds").unwrap();
    let files = vec![("INPUT_NOTES".to_string(), vec![notes])];
    // As it goes before every start: the row that says so has no time.
    let (core, copied, chosen) = (f.core.core.clone(), c.clone(), files.clone());
    let runtime = f.core.runtime.as_ref().unwrap();
    let copied = runtime.block_on(async move {
        let stop = tokio_util::sync::CancellationToken::new();
        core.files_here(copied.id, &copied, &chosen, &stop).await
    });
    assert!(copied.unwrap().is_some());
    let row = f.core.state().command_runs[&c.id].clone();
    assert!(row.sending.is_some(), "{row:?}");
    assert_eq!(row.clock.read(), None);

    let began = Instant::now();
    f.act(Action::RunCommand(
        p.id,
        c.id,
        Some(command_hash(&c)),
        vec![],
        files,
    ));
    assert_eq!(done(&f, c.id), RunStatus::Exited(Some(0)));
    let shown = f.core.state().command_runs[&c.id].clock.read();
    assert!(shown.expect("a time") <= began.elapsed());
    assert_eq!(past(&f, p.id, c.id)[0].clock.read(), shown);
}

/// The network tells of another computer's pull, push or check only once
/// that is over, and how long it took.
#[test]
fn what_another_computer_did_by_a_grant_is_listed_by_when_it_began() {
    let (f, p, c) = command("echo hi");
    let used = crate::net::NetEvent::UsedGrant {
        project: p,
        command: c.id,
        peer: uuid::Uuid::from_u128(1),
        outcome: Outcome::Completed,
        took: Some(Duration::from_secs(600)),
    };
    let runtime = f.core.runtime.as_ref().unwrap();
    runtime.block_on(f.core.core.other_net_event(used));
    let run = &past(&f, p, c.id)[0];
    let ago = crate::transfer::projects::now_ms() - run.at_ms;
    assert!((600_000..605_000).contains(&ago), "{ago} ms ago");
    assert_eq!(run.clock.read(), Some(Duration::from_secs(600)));
}
