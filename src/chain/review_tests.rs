use super::super::testing::{chain, command, group, project, step};
use super::*;
use crate::chain::{Until, When};
use crate::input_types::{InputType, TypedInput};
use crate::model::CommandId;

fn garden() -> Project {
    project(vec![
        command(1, "Build", "make"),
        command(2, "Deploy", "./deploy.sh $INPUT_ENV"),
        command(3, "Lint", "make lint"),
    ])
}

fn release() -> Chain {
    let id = |n| CommandId::from_u128(n);
    chain([step(id(1)), group("Ship", [step(id(2))])])
}

/// What was looked over is what runs: anything else of it needs a new look.
#[test]
fn a_review_covers_all_that_the_chain_would_run() {
    let reviewed = release().review(&garden()).unwrap();
    assert_eq!(release().review(&garden()).unwrap(), reviewed);
    type Changes = [(&'static str, fn(&mut Project)); 6];
    let changes: Changes = [
        ("text", |p| p.commands[0].line = "make all".into()),
        ("name", |p| p.commands[0].label = "Build all".into()),
        ("description", |p| p.commands[0].description = "x".into()),
        ("system", |p| p.commands[0].created_on = Os::MacOs),
        ("input types", |p| {
            p.commands[1].input_types = vec![TypedInput {
                var: "INPUT_ENV".into(),
                kind: InputType::builtin("name"),
            }];
        }),
        ("folder", |p| {
            p.folders[0].local_path = Some("/home/me/Dev/other".into());
        }),
    ];
    for (what, change) in changes {
        let mut p = garden();
        change(&mut p);
        assert_ne!(release().review(&p).unwrap(), reviewed, "{what}");
    }
    let id = CommandId::from_u128;
    let others = [
        chain([group("Ship", [step(id(2))]), step(id(1))]),
        chain([step(id(1)), group("Ship it", [step(id(2))])]),
        chain([step(id(1)), group("Ship", [step(id(2))]).on(When::Always)]),
        chain([
            step(id(1)),
            group("Ship", [step(id(2))]).times(Until::Count, 2),
        ]),
        chain([
            step(id(1)).times(Until::Passes, 5),
            group("Ship", [step(id(2))]),
        ]),
        chain([step(id(1)), step(id(2))]),
    ];
    for other in others {
        assert_ne!(other.review(&garden()).unwrap(), reviewed, "{other:?}");
    }
}

#[test]
fn identical_scripts_are_still_separate_commands() {
    let mut p = garden();
    let mut other = p.commands[0].clone();
    other.id = CommandId::from_u128(4);
    let second = chain([step(other.id)]);
    p.commands.push(other);
    let first = chain([step(p.commands[0].id)]);
    let a = first.outline(&p).unwrap();
    let b = second.outline(&p).unwrap();
    assert_eq!(a.chain, b.chain);
    assert_ne!(a.stamp, b.stamp);
    assert_ne!(first.review(&p).unwrap(), second.review(&p).unwrap());
}

#[test]
fn what_the_chain_does_not_run_changes_no_review() {
    let reviewed = release().review(&garden()).unwrap();
    let mut p = garden();
    p.commands[2].line = "make lint-all".into();
    p.commands[0].last_run_hash = Some("ff".into());
    p.name = "Garden planner".into();
    assert_eq!(release().review(&p).unwrap(), reviewed);
}

#[test]
fn another_computer_gets_every_step_as_it_is_and_not_where_it_runs() {
    let p = garden();
    let outline = release().outline(&p).unwrap();
    let lines: Vec<(&str, &str)> = outline
        .chain
        .numbered()
        .into_iter()
        .map(|(_, s)| (s.command.label.as_str(), s.command.line.as_str()))
        .collect();
    assert_eq!(
        lines,
        [("Build", "make"), ("Deploy", "./deploy.sh $INPUT_ENV")]
    );
    let sent = serde_json::to_string(&outline).unwrap();
    assert!(!sent.contains("/home/me"), "{sent}");
    assert_eq!(serde_json::from_str::<Outline>(&sent).unwrap(), outline);
}

#[test]
fn a_chain_with_a_command_gone_or_no_folder_has_no_review() {
    let mut p = garden();
    p.folders[0].local_path = None;
    assert_eq!(
        release().review(&p).unwrap_err(),
        "Set the primary folder before running this chain."
    );
    p.commands.remove(1);
    assert!(
        release()
            .review(&p)
            .unwrap_err()
            .contains("step 2.1 is gone")
    );
    assert!(release().outline(&p).is_err());
}
