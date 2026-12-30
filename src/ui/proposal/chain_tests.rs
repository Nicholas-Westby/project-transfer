use super::*;
use crate::chain::{Group, Step, Until, When};

fn step(name: &str, when: When, repeat: Option<Repeat>) -> Item<Shown> {
    let command = Shown {
        label: name.into(),
        line: "make".into(),
        description: String::new(),
        input_types: Vec::new(),
        created_on: Os::current(),
        project: None,
        folder: None,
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
