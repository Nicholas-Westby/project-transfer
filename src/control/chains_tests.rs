use super::*;
use crate::chain::testing::{chain, command, group, step};
use crate::chain::{BuiltIn, Ready};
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

/// What the app does itself has no script to read, and says so in words.
#[test]
fn a_built_in_step_is_listed_and_written_by_its_word() {
    let id = uuid::Uuid::from_u128;
    let push = BuiltIn {
        over: true,
        ..BuiltIn::with(Task::PushFiles, id(7), "Laptop")
    };
    let steps: Chain<Shown> = chain([
        step(BuiltIn::alone(Task::Environment).shown()),
        step(push.shown()),
    ]);
    let listed = steps_listed(&steps);
    assert_eq!(
        listed[0],
        json!({
            "step": "1",
            "built_in": "environment",
            "description": BuiltIn::alone(Task::Environment).about(),
        })
    );
    assert_eq!(
        listed[1],
        json!({
            "step": "2",
            "built_in": "push_files",
            "computer": "Laptop",
            "replace_changes": true,
            "description": push.about(),
            "if": "all_passed",
        })
    );

    let read = read(&json!([
        {"built_in": "pull_files"},
        {"built_in": "push_files", "computer": " Laptop ", "replace_changes": true},
    ]));
    let read = read.unwrap();
    let asked: Vec<_> = read
        .numbered()
        .into_iter()
        .map(|(_, s)| s.command.built_in.clone().unwrap())
        .collect();
    let with = |task, with: Option<&str>, over| NamedTask {
        task,
        with: with.map(String::from),
        over,
    };
    assert_eq!(
        asked,
        [
            with(Task::PullFiles, None, false),
            with(Task::PushFiles, Some("Laptop"), true)
        ]
    );
}

#[test]
fn a_built_in_step_takes_only_what_it_can_use() {
    let why = |step: Value| super::read(&json!([step])).unwrap_err();
    let unknown = why(json!({"built_in": "restore"}));
    assert_eq!(
        unknown,
        "The \"built_in\" of step 1 of the chain is one of \"push_files\", \"pull_files\", \
         \"compare_project\", \"transfer_status\", \"environment\" or \"backup\"."
    );
    let both = why(json!({"built_in": "backup", "run": "Build"}));
    assert!(both.contains("takes no \"run\""), "{both}");
    let over = why(json!({"built_in": "backup", "replace_changes": true}));
    assert!(over.starts_with("Only push_files and pull_files"), "{over}");
    let with = why(json!({"built_in": "environment", "computer": "Laptop"}));
    assert!(with.contains("Leave out \"computer\""), "{with}");
    let none = why(json!({"run": "Build", "computer": "Laptop"}));
    assert!(
        none.starts_with("Only a step with a \"built_in\""),
        "{none}"
    );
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
    let mut steps = release();
    // One is of another project, which the list says beside its name.
    let mut last = 0;
    steps.each_mut(|s| {
        last += 1;
        s.project = (last == 3).then(|| "shared-tools".into());
    });
    let mut listed = steps_listed(&steps);
    strip(&mut listed);
    let names = steps.map(|_, s| {
        Ok::<_, String>(Named {
            project: s.project.clone(),
            ..Named::from(s.label.as_str())
        })
    });
    let read = read(&listed).unwrap();
    assert_eq!(read, names.unwrap().tidied());
    let tidy = &read.numbered()[2].1.command;
    assert_eq!(tidy.project.as_deref(), Some("shared-tools"));
}

#[test]
fn a_step_runs_if_all_before_it_passed_unless_it_says_otherwise() {
    let read = read(&json!([
        {"run": " Build "},
        {"run": "Test"},
        {"steps": [{"run": "Lint", "repeat": {"until": "count", "times": 2}}], "if": "always"},
    ]));
    let named = |name: &str| step(Named::from(name));
    let want = chain([
        named("Build").on(When::Always),
        named("Test").on(When::AllPassed),
        group("", [named("Lint").on(When::Always).times(Until::Count, 2)]).on(When::Always),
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
    let neither = "Step 2.2 of the chain needs the command it runs, by name or id, in \"run\", \
                   what the app does itself in \"built_in\" or, for a group, the steps in it in \
                   \"steps\".";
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
        why(nested(json!({"run": "Format", "project": " "}))),
        "The \"project\" of step 2.2 of the chain is empty. Give the name or id of the project \
         its command is of, or leave it out for the chain's own."
    );
    assert_eq!(
        why(nested(
            json!({"group": "Tidy", "project": "tools", "steps": [{"run": "Format"}]})
        )),
        "Step 2.2 of the chain is a group, which has no project. Give \"project\" to the steps \
         in it."
    );
    let no_limit = why(nested(
        json!({"run": "Deploy", "repeat": {"until": "passes"}}),
    ));
    assert!(no_limit.contains("missing field `times`"), "{no_limit}");
}
