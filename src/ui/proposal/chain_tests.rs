use super::*;
use crate::chain::{Group, Step, Task, Until, When};

fn step(name: &str, when: When, repeat: Option<Repeat>) -> Item<Shown> {
    let command = Shown {
        label: name.into(),
        line: "make".into(),
        description: String::new(),
        input_types: Vec::new(),
        created_on: Os::current(),
        project: None,
        folder: None,
        built_in: None,
    };
    Item::Step(Step {
        command,
        when,
        repeat,
    })
}

#[test]
fn steps_are_listed_with_the_apps_words_before_any_name() {
    let tests = step("Test: if it failed", When::Always, None);
    let fix = step("Fix", When::Failure, None);
    let group = Item::Group(Group {
        name: "Until green".into(),
        when: When::AllPassed,
        steps: vec![tests, fix],
        repeat: Some(Repeat::new(Until::Passes)),
    });
    let mut format = step("Format", When::AllPassed, None);
    if let Item::Step(s) = &mut format {
        s.command.project = Some("shared-tools".into());
    }
    let chain = Chain {
        steps: vec![step("Build", When::Always, None), group, format],
    };
    assert_eq!(
        listed(&chain),
        "Step: Build\n\
         Group, if all earlier steps passed, until it passes, up to 5 times, 10 seconds \
         apart: Until green\n    \
             Step: Test: if it failed\n    \
             Step, if the last step failed: Fix\n\
         Step, if all earlier steps and groups passed: Format\n    \
             In the project: shared-tools"
    );
}

/// A change that has a step replace what another computer changed says so:
/// nothing else about the step is different.
#[test]
fn a_step_that_goes_over_changes_says_whose() {
    let listed_as = |over: bool, task: Task| {
        let b = BuiltIn {
            over,
            ..BuiltIn::with(task, uuid::Uuid::nil(), "Laptop")
        };
        let mut item = step("", When::Always, None);
        if let Item::Step(s) = &mut item {
            s.command = b.shown();
        }
        listed(&Chain { steps: vec![item] })
    };
    let push = listed_as(false, Task::PushFiles);
    assert_eq!(push, "Step: Push files to Laptop");
    let over = listed_as(true, Task::PushFiles);
    assert_eq!(
        over,
        format!("{push}\n    Replaces changes made on: Laptop")
    );
    let pull = listed_as(true, Task::PullFiles);
    assert!(
        pull.ends_with("\n    Replaces changes made on: this computer"),
        "{pull}"
    );
    assert!(!listed_as(true, Task::CompareProject).contains("Replaces"));
}
