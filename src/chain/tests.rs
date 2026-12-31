use super::testing::{chain, command, group, id, project, step};
use super::*;
use serde_json::json;
use uuid::Uuid;

const BUILD: Uuid = Uuid::from_u128(1);
const TEST: Uuid = Uuid::from_u128(2);
const DEPLOY: Uuid = Uuid::from_u128(3);

/// What a chain was before groups could hold groups: a list of groups of
/// commands. Read by an older version again, it is still that.
#[test]
fn a_chain_saved_by_an_older_version_loads_and_is_written_back_the_same() {
    let old = json!({"groups": [
        {"name": "Check", "when": "Always", "steps": [
            {"command": BUILD, "when": "Always"},
            {"command": TEST, "when": "Success"},
        ]},
        {"name": "Ship", "when": "AllPassed", "steps": [
            {"command": DEPLOY, "when": "Always"},
        ]},
    ]});
    let read: Chain = serde_json::from_value(old.clone()).unwrap();
    let want = chain([
        group(
            "Check",
            [step(BUILD).on(When::Always), step(TEST).on(When::Success)],
        )
        .on(When::Always),
        group("Ship", [step(DEPLOY).on(When::Always)]),
    ]);
    assert_eq!(read, want);
    assert_eq!(serde_json::to_value(&read).unwrap(), old);
}

fn nested() -> Chain {
    chain([
        step(BUILD).on(When::Always),
        group(
            "Until green",
            [
                step(TEST).on(When::Always),
                group("", [step(BUILD).on(When::Always)]).on(When::Failure),
            ],
        )
        .times(Until::Passes, 5),
        step(DEPLOY).times(Until::Count, 2),
    ])
}

#[test]
fn groups_in_groups_and_how_often_each_runs_are_kept() {
    let text = serde_json::to_string(&nested()).unwrap();
    assert_eq!(serde_json::from_str::<Chain>(&text).unwrap(), nested());
}

#[test]
fn a_step_goes_by_where_it_stands() {
    let numbers = |c: &Chain| -> Vec<(String, Uuid)> {
        let steps = c.numbered().into_iter();
        steps
            .map(|(n, s)| (n, s.command.command().unwrap().id))
            .collect()
    };
    let want = [("1", BUILD), ("2.1", TEST), ("2.2.1", BUILD), ("3", DEPLOY)];
    let want: Vec<_> = want.iter().map(|(n, c)| (n.to_string(), *c)).collect();
    assert_eq!(numbers(&nested()), want);
    assert_eq!(nested().len_steps(), 4);
    // Each command once, in the order they first stand.
    let once = [BUILD, TEST, DEPLOY].map(CommandRef::from);
    assert_eq!(nested().commands(), once);
    let groups = nested();
    let want = [("2".to_string(), "Until green"), ("2.2".to_string(), "")];
    assert_eq!(groups.group_names(), want);
}

#[test]
fn a_condition_looks_at_the_last_step_or_at_all_of_them() {
    let runs = |last: Option<bool>, all: bool| {
        let runs = When::ALL.into_iter().filter(|w| w.allows(last, all));
        runs.collect::<Vec<_>>()
    };
    use When::*;
    // The first step has none before it, whatever it was told when it
    // stood elsewhere.
    assert_eq!(runs(None, true), When::ALL);
    assert_eq!(runs(Some(true), true), [AllPassed, Success, Always]);
    assert_eq!(runs(Some(false), false), [Failure, AnyFailed, Always]);
    // A failure that a later step put right.
    assert_eq!(runs(Some(true), false), [Success, AnyFailed, Always]);
}

#[test]
fn the_first_of_a_group_keeps_no_condition_that_could_come_back() {
    let c = chain([
        step(BUILD).on(When::Failure),
        group("  Ship  ", [step(DEPLOY).on(When::AnyFailed)]).on(When::Success),
    ]);
    let want = chain([
        step(BUILD).on(When::Always),
        group("Ship", [step(DEPLOY).on(When::Always)]).on(When::Success),
    ]);
    assert_eq!(c.tidied(), want);
}

#[test]
fn a_chain_past_its_limits_is_refused_with_what_to_do() {
    let why = |c: Chain| c.check_shape().unwrap_err();
    assert!(nested().check_shape().is_ok());
    assert_eq!(why(Chain::default()), "Add a step to the chain.");
    assert_eq!(
        why(chain([step(BUILD), group("Ship", [])])),
        "Add a step to group 2, or remove it."
    );
    assert_eq!(
        why(chain((0..101).map(|_| step(BUILD)))),
        "The chain has 101 steps, and 100 is the most one can have. Split it, or have one \
         command do the work of several."
    );
    let deep = |n: usize| (0..n).fold(step(BUILD), |inner, _| group("", [inner]));
    assert!(chain([deep(5)]).check_shape().is_ok());
    assert_eq!(
        why(chain([deep(6)])),
        "Groups go at most 5 deep. Move group 1.1.1.1.1.1 out of the one it is in."
    );
    // Far past it, as a computer changed to send anything could: nothing
    // goes that deep to find out.
    assert!(why(chain([deep(5_000)])).starts_with("Groups go at most 5 deep."));
    assert_eq!(
        why(chain([group(&"x".repeat(101), [step(BUILD)])])),
        "The name of group 1 is over 100 characters. Give it a shorter one."
    );
}

#[test]
fn every_repeat_has_a_limit_and_together_they_have_one_too() {
    let why = |c: Chain| c.check_shape().unwrap_err();
    let often = |n| step(BUILD).times(Until::Passes, n);
    assert_eq!(
        why(chain([often(1)])),
        "Choose from 2 to 1,000 times for step 1, not 1."
    );
    assert_eq!(
        why(chain([group("", [often(1_001)])])),
        "Choose from 2 to 1,000 times for step 1.1, not 1,001."
    );
    let mut slow = often(2);
    slow.repeat_mut().as_mut().unwrap().wait_s = 3_601;
    assert_eq!(
        why(chain([slow])),
        "Choose at most 3,600 seconds between two times of step 1, not 3,601."
    );
    let within = |a, b| chain([group("", [often(a)]).times(Until::Count, b)]);
    assert!(within(1_000, 10).check_shape().is_ok());
    assert_eq!(
        why(within(1_000, 11)),
        "Step 1.1 could run 11,000 times, and 10,000 is the most. Lower how often it repeats, \
         or a group it is in."
    );
    // As often as it can be told to, in every group it can be in.
    let most = (0..5).fold(often(1_000), |inner, _| {
        group("", [inner]).times(Until::Count, 1_000)
    });
    assert!(why(chain([most])).contains("is the most"));
}

#[test]
fn a_step_runs_a_command_the_project_has() {
    let mut p = project(vec![
        command(1, "Build", "make"),
        command(2, "Test", "make test"),
    ]);
    let c = chain([step(BUILD), group("", [step(TEST)])]);
    assert_eq!(c.check(&[], &p), Ok(()));
    p.commands[1].deleted = true;
    let gone = "The command of step 2.1 is gone from this project. Choose another command for it, \
                or remove the step.";
    assert_eq!(c.check(&[], &p), Err(gone.into()));
    // Neither another chain nor a command the app has built in is a step.
    p.commands[1] = super::testing::saved(2, "Test", chain([step(BUILD)]));
    assert_eq!(c.check(&[], &p), Err(gone.into()));
    p.commands[1] = crate::remote_commands::pull_files(&[], 1);
    p.commands[1].id = id(2);
    assert_eq!(c.check(&[], &p), Err(gone.into()));
}
