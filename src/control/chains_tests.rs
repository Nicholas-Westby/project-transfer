use super::*;
use crate::chain::Ready;
use crate::chain::testing::{chain, command, group, step};
use crate::input_types::{InputType, TypedInput};

fn release() -> Chain<Shown> {
    let mut tag = command(1, "Tag", "git tag \"$INPUT_TAG\"");
    tag.description = "Tags the release.".into();
    tag.input_types = vec![TypedInput {
        var: "INPUT_TAG".into(),
        kind: InputType::builtin("name"),
    }];
    let mut wait = step(command(2, "Is it up", "curl -f localhost"));
    *wait.repeat_mut() = Some(Repeat {
        until: Until::Passes,
        times: 5,
        wait_s: 10,
    });
    let steps: Chain<Ready> = chain([
        step(tag).on(When::Always),
        group(
            "Check",
            [wait, step(command(3, "Log", "cat log")).on(When::Failure)],
        )
        .times(Until::Count, 2),
    ]);
    steps.shown()
}

#[test]
fn a_chain_is_listed_step_by_step_with_what_each_runs() {
    assert_eq!(
        steps_listed(&release()),
        json!([
            {
                "step": "1",
                "run": "Tag",
                "command": "git tag \"$INPUT_TAG\"",
                "description": "Tags the release.",
            },
            {
                "step": "2",
                "group": "Check",
                "if": "all_passed",
                "repeat": {"until": "count", "times": 2, "wait_seconds": 0},
                "steps": [
                    {
                        "step": "2.1",
                        "run": "Is it up",
                        "command": "curl -f localhost",
                        "description": "",
                        "repeat": {"until": "passes", "times": 5, "wait_seconds": 10},
                    },
                    {
                        "step": "2.2",
                        "run": "Log",
                        "command": "cat log",
                        "description": "",
                        "if": "last_failed",
                    },
                ],
            },
        ])
    );
    let inputs = inputs_listed(&release());
    assert_eq!(inputs.len(), 1);
    let given = ["name", "step", "label", "type"].map(|k| inputs[0][k].clone());
    assert_eq!(given, ["1.INPUT_TAG", "1", "Tag", "name"]);
}

/// A program that read the list writes a chain the same way, without what
/// only the list says.
#[test]
fn a_chain_is_written_as_it_is_listed() {
    fn strip(steps: &mut Value) {
        for step in steps.as_array_mut().unwrap() {
            let step = step.as_object_mut().unwrap();
            for only_listed in ["step", "command", "description"] {
                step.remove(only_listed);
            }
            if let Some(inner) = step.get_mut("steps") {
                strip(inner);
            }
        }
    }
    let mut listed = steps_listed(&release());
    strip(&mut listed);
    let names = release().map(|_, s| Ok::<_, String>(s.label.clone()));
    assert_eq!(read(&listed).unwrap(), names.unwrap().tidied());
}

#[test]
fn a_step_runs_if_all_before_it_passed_unless_it_says_otherwise() {
    let read = read(&json!([
        {"run": " Build "},
        {"run": "Test"},
        {"steps": [{"run": "Lint", "repeat": {"until": "count", "times": 2}}], "if": "always"},
    ]));
    let want = chain([
        step("Build".to_string()).on(When::Always),
        step("Test".to_string()).on(When::AllPassed),
        group(
            "",
            [step("Lint".to_string())
                .on(When::Always)
                .times(Until::Count, 2)],
        )
        .on(When::Always),
    ]);
    assert_eq!(read.unwrap(), want);
}

#[test]
fn a_slip_is_said_with_the_step_it_is_in() {
    let why = |v: Value| read(&v).unwrap_err();
    assert!(why(json!("Build")).starts_with("\"chain\" is a list of steps"));
    assert_eq!(
        why(json!([{"run": "Build", "if": "always"}])),
        "Step 1 of the chain is the first of its steps, which always runs. Leave out its \"if\"."
    );
    let nested = |step: Value| json!([{"run": "Build"}, {"steps": [{"run": "Test"}, step]}]);
    assert_eq!(
        why(nested(json!({"run": "Deploy", "if": "success"}))),
        "The \"if\" of step 2.2 of the chain is one of \"all_passed\", \"last_passed\", \
         \"last_failed\", \"any_failed\" or \"always\"."
    );
    assert_eq!(
        why(nested(
            json!({"run": "Deploy", "repeat": {"until": "done", "times": 2}})
        )),
        "The \"until\" of step 2.2 of the chain is one of \"passes\", \"fails\" or \"count\"."
    );
    let neither = "Step 2.2 of the chain needs either the command it runs, by name or id, in \
                   \"run\", or, for a group, the steps in it in \"steps\".";
    for step in [
        json!({}),
        json!({"run": " "}),
        json!({"group": "Ship"}),
        json!({"run": "Deploy", "steps": [{"run": "Test"}]}),
        json!({"run": "Deploy", "group": "Ship"}),
    ] {
        assert_eq!(why(nested(step)), neither);
    }
    // What only the list says, and a slip of the pen.
    let unknown = why(nested(json!({"run": "Deploy", "command": "make"})));
    assert!(
        unknown
            .starts_with("Step 2.2 of the chain isn't what a step takes: unknown field `command`"),
        "{unknown}"
    );
    assert_eq!(
        why(nested(json!({"run": "Format", "project": "tools"}))),
        "Step 2.2 of the chain names a project. A proposed chain runs commands of its own \
         project alone; its user can add others there."
    );
    let no_limit = why(nested(
        json!({"run": "Deploy", "repeat": {"until": "passes"}}),
    ));
    assert!(no_limit.contains("missing field `times`"), "{no_limit}");
}
