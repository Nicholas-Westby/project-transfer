//! Chains on the computer they are saved on, for its user. What paired
//! computers may run of them is in `chains_shared`. The commands print what
//! they do, in words that the shell of every system takes.

use super::*;
use crate::chain::testing::{chain, fails_when, group, step, untimed};
use crate::chain::{Args, Chain, Until, When};
use crate::command_text::CommandText;
use crate::core::ChainEdit;
use crate::model::{Command, CommandId, Project};

pub(super) fn setup(lines: &[&str]) -> (Fixture, Project) {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    for (i, line) in lines.iter().enumerate() {
        f.act(Action::AddCommand(
            p.id,
            CommandText::new(format!("Task {i}"), *line),
        ));
    }
    let p = f.project();
    (f, p)
}

pub(super) fn edit_of(p: &Project, id: Option<CommandId>, steps: Chain) -> ChainEdit {
    ChainEdit {
        minimum_s: None,
        share: false,
        gated: false,
        project: p.id,
        id,
        name: "Test chain".into(),
        description: String::new(),
        seen: steps.texts(&[], p),
        steps,
        computers: Vec::new(),
    }
}

pub(super) fn save(f: &Fixture, p: &Project, steps: Chain) -> Command {
    f.act(Action::SaveChain(edit_of(p, None, steps).into()));
    let saved = f.store().load_projects().unwrap();
    let c = saved[0].commands.last().unwrap().clone();
    assert!(c.chain.is_some(), "{}", f.last_activity().text);
    c
}

pub(super) fn run(p: &Project, c: &Command, args: Vec<Args>) -> Action {
    let hash = c.chain.as_ref().unwrap().review(&[], p).unwrap();
    Action::RunChain(p.id, c.id, hash, args)
}

pub(super) fn done(f: &Fixture, id: CommandId) -> RunStatus {
    wait_until(&f.core, "chain to finish", |s| {
        s.command_runs
            .get(&id)
            .is_some_and(|r| r.status != RunStatus::Running)
    });
    f.core.state().command_runs[&id].status.clone()
}

fn printed(f: &Fixture, id: CommandId) -> Vec<String> {
    let s = f.core.state();
    let lines = s.command_runs[&id].lines.iter();
    lines.map(|l| l.text.clone()).collect()
}

/// What the commands of the chain `id` printed, without its own lines.
pub(super) fn did(f: &Fixture, id: CommandId) -> String {
    let lines = printed(f, id);
    let marked = lines.iter().filter_map(|l| l.strip_prefix("> "));
    marked.collect::<Vec<_>>().join(" ")
}

#[test]
fn conditions_follow_what_ran_and_every_group_remembers_failures() {
    use When::*;
    let (f, p) = setup(&[
        "echo '> a'",
        "echo '> b'; exit 3",
        "echo '> wrong'",
        "echo \"> $INPUT_NOTE\"",
        "echo '> finish'",
    ]);
    let id = |n: usize| p.commands[n].id;
    let steps = chain([
        group(
            "Stage",
            [
                step(id(0)),
                step(id(1)).on(Success),
                step(id(2)).on(Success),
                step(id(3)).on(Failure),
                step(id(4)).on(Always),
            ],
        ),
        group("", [step(id(2))]).on(Success),
        group("", [step(id(3))]).on(Failure),
    ]);
    let c = save(&f, &p, steps);
    let mut args = vec![Args::default(); 7];
    for (at, note) in [(3, "handled"), (6, "recovered")] {
        args[at].values = vec![("INPUT_NOTE".into(), note.into())];
    }
    f.act(run(&p, &c, args));
    // It ends as the first step that failed did.
    assert_eq!(done(&f, c.id), RunStatus::Exited(Some(3)));
    assert_eq!(did(&f, c.id), "a b handled finish recovered");
    let lines = printed(&f, c.id);
    for said in [
        "Group 1, Stage",
        "1.1 Task 0",
        "Task 0 passed in <time>.",
        "Task 1 failed with exit code 3 after <time>.",
        "Skipped 1.3 Task 2: it runs only if the last step passed.",
        "Skipped group 2: it runs only if the last group passed.",
    ] {
        assert!(
            lines.iter().any(|l| untimed(l) == said),
            "{said}: {lines:#?}"
        );
    }
}

/// A group holds steps and groups, and counts as one step where it stands.
#[test]
fn a_group_inside_a_group_passes_or_fails_as_one_step() {
    let (f, p) = setup(&["echo '> a'", "exit 2", "echo '> fixed'", "echo '> wrong'"]);
    let id = |n: usize| p.commands[n].id;
    let steps = chain([
        group(
            "Outer",
            [
                step(id(0)),
                group("Inner", [step(id(1)), step(id(3))]),
                step(id(2)).on(When::Failure),
                step(id(3)),
            ],
        ),
        step(id(3)),
        step(id(0)).on(When::Always),
    ]);
    let c = save(&f, &p, steps);
    f.act(run(&p, &c, vec![Args::default(); 7]));
    assert_eq!(done(&f, c.id), RunStatus::Exited(Some(2)));
    assert_eq!(did(&f, c.id), "a fixed a");
}

/// Fix, then check again: what the last time did counts, and each time
/// starts afresh.
#[test]
fn a_group_repeats_until_it_passes_and_then_counts_as_passed() {
    let (f, p) = setup(&[
        &format!("echo '> check'; {}", fails_when("-lt", 3)),
        "echo '> fix'",
        "echo '> ship'",
    ]);
    let id = |n: usize| p.commands[n].id;
    let retry = group("Until green", [step(id(0)), step(id(1)).on(When::Failure)]);
    let c = save(&f, &p, chain([retry.times(Until::Passes, 5), step(id(2))]));
    f.act(run(&p, &c, vec![Args::default(); 3]));
    assert_eq!(done(&f, c.id), RunStatus::Exited(Some(0)));
    assert_eq!(did(&f, c.id), "check fix check fix check ship");
    let lines = printed(&f, c.id);
    let tries: Vec<&String> = lines.iter().filter(|l| l.contains(" · try ")).collect();
    assert_eq!(
        tries,
        [
            "Group 1, Until green · try 1 of at most 5",
            "Group 1, Until green · try 2 of at most 5",
            "Group 1, Until green · try 3 of at most 5",
        ]
    );
}

#[test]
fn a_step_that_never_passes_stops_at_its_limit_and_has_failed() {
    let (f, p) = setup(&["echo '> try'; exit 4", "echo '> wrong'"]);
    let id = |n: usize| p.commands[n].id;
    let steps = chain([step(id(0)).times(Until::Passes, 3), step(id(1))]);
    let c = save(&f, &p, steps);
    f.act(run(&p, &c, vec![Args::default(); 2]));
    assert_eq!(done(&f, c.id), RunStatus::Exited(Some(4)));
    assert_eq!(did(&f, c.id), "try try try");
    let lines = printed(&f, c.id);
    assert!(
        lines
            .iter()
            .any(|l| l == "1 Task 0 didn't pass in 3 tries."),
        "{lines:#?}"
    );
}

/// Each of a set number of times runs, whatever the one before did, and a
/// failure in any is one of the step.
#[test]
fn a_step_that_runs_a_number_of_times_runs_them_all() {
    let (f, p) = setup(&[
        &format!("echo '> run'; {}", fails_when("-eq", 2)),
        "echo '> report'",
    ]);
    let id = |n: usize| p.commands[n].id;
    let steps = chain([
        step(id(0)).times(Until::Count, 3),
        step(id(1)).on(When::Failure),
    ]);
    let c = save(&f, &p, steps);
    f.act(run(&p, &c, vec![Args::default(); 2]));
    assert_eq!(done(&f, c.id), RunStatus::Exited(Some(1)));
    assert_eq!(did(&f, c.id), "run run run report");
}

/// Until it fails, such as to find a test that fails now and then.
#[test]
fn a_step_that_runs_until_it_fails_has_then_failed() {
    let (f, p) = setup(&[&format!("echo '> run'; {}", fails_when("-ge", 3))]);
    let steps = chain([step(p.commands[0].id).times(Until::Fails, 10)]);
    let c = save(&f, &p, steps);
    f.act(run(&p, &c, vec![Args::default()]));
    assert_eq!(done(&f, c.id), RunStatus::Exited(Some(1)));
    assert_eq!(did(&f, c.id), "run run run");
}

#[test]
fn stopping_a_chain_stops_the_active_step_and_skips_even_always() {
    let (f, p) = setup(&["echo ready; sleep 300", "echo '> wrong'"]);
    let id = |n: usize| p.commands[n].id;
    let c = save(&f, &p, chain([step(id(0)), step(id(1)).on(When::Always)]));
    f.act(run(&p, &c, vec![Args::default(); 2]));
    wait_until(&f.core, "first step", |s| {
        s.command_runs[&c.id]
            .lines
            .iter()
            .any(|l| l.text == "ready")
    });
    let at = f.core.state().command_runs[&c.id].at.clone();
    assert_eq!(at.as_deref(), Some("Running 1 Task 0"));
    f.act(Action::StopCommand(c.id));
    assert_eq!(done(&f, c.id), RunStatus::Exited(None));
    assert_eq!(f.core.state().command_runs[&c.id].at, None);
    assert_eq!(did(&f, c.id), "");
}

/// Stop works while nothing runs either: here between two tries that are
/// an hour apart.
#[test]
fn stopping_a_chain_ends_the_wait_before_the_next_try() {
    let (f, p) = setup(&["echo '> try'; exit 1"]);
    let mut again = step(p.commands[0].id).times(Until::Passes, 5);
    again.repeat_mut().as_mut().unwrap().wait_s = 3_600;
    let c = save(&f, &p, chain([again]));
    f.act(run(&p, &c, vec![Args::default()]));
    wait_until(&f.core, "the wait", |s| {
        let at = s.command_runs[&c.id].at.as_deref();
        at == Some("Waiting 3,600 seconds to run 1 Task 0 again")
    });
    f.act(Action::StopCommand(c.id));
    assert_eq!(done(&f, c.id), RunStatus::Exited(None));
    assert_eq!(did(&f, c.id), "try");
}

#[test]
fn only_the_current_step_receives_the_reply_and_neither_log_nor_history_keeps_it() {
    #[cfg(unix)]
    let line = "printf 'Continue? '; read -r x; test \"$x\" = choice";
    #[cfg(windows)]
    let line = "[Console]::Write('Continue? '); if ([Console]::ReadLine() -ne 'choice') {exit 4}";
    let (f, p) = setup(&[line]);
    let id = p.commands[0].id;
    let c = save(&f, &p, chain([step(id), step(id)]));
    f.act(run(&p, &c, vec![Args::default(); 2]));
    let mut previous = None;
    for _ in 0..2 {
        wait_until(&f.core, "prompt on the chain's output panel", |s| {
            s.command_runs.get(&c.id).is_some_and(|r| {
                r.input
                    .as_ref()
                    .is_some_and(|input| Some(input.id) != previous)
                    && r.lines
                        .last()
                        .is_some_and(|l| l.text.ends_with("Continue? "))
            })
        });
        let input = f.core.state().command_runs[&c.id].input.clone().unwrap();
        previous = Some(input.id);
        input.send(Some("choice".into())).unwrap();
    }
    assert_eq!(done(&f, c.id), RunStatus::Exited(Some(0)));
    let s = f.core.state();
    assert!(s.command_runs[&c.id].input.is_none());
    assert!(
        s.command_runs[&c.id]
            .lines
            .iter()
            .all(|l| !l.text.contains("choice"))
    );
    assert!(s.activity.iter().all(|l| !l.text.contains("choice")));
    // The history of the chain and of its step has the prompt alone.
    for of in [c.id, id] {
        let mut runs = s.history.recent(p.id, crate::model::groups::Row::Here(of));
        let kept = runs.next().unwrap().output.lines();
        let kept: Vec<_> = kept.map(|l| l.text.as_str()).collect();
        assert!(kept.iter().any(|l| l.ends_with("Continue? ")), "{kept:?}");
        assert!(kept.iter().all(|l| !l.contains("choice")), "{kept:?}");
    }
}
