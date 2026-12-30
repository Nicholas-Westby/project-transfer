//! The help's parts on chains, held to what the API lists, runs and takes.

use super::tests::{examples, keys, offer, text};
use crate::chain::testing::{chain, command, group, step};
use crate::chain::{
    Chain, Item, MAX_DEPTH, MAX_RUNS, MAX_STEPS, MAX_TIMES, MAX_WAIT_S, Outline, Ready, Repeat,
    Shown, Until, When,
};
use crate::control::commands::{Offered, inputs_for, listed};
use crate::control::proposal_body::{ItemBody, WhatBody};
use crate::control::run::RunBody;
use crate::input_types::{InputType, TypedInput};
use crate::model::Command;
use crate::proposals::Named;
use serde_json::Value;

/// `Release` of the example.
fn release() -> Offered {
    let takes_env = |mut c: Command| {
        c.input_types = vec![TypedInput {
            var: "INPUT_ENV".into(),
            kind: InputType::builtin("name"),
        }];
        c
    };
    let mut deploy = command(3, "Deploy", "./deploy.sh \"$INPUT_ENV\"");
    deploy.description = "Puts the build on a server.".into();
    let back = command(4, "Roll back", "./deploy.sh --previous \"$INPUT_ENV\"");
    let mut test = step(command(1, "Test", "cargo test"));
    *test.repeat_mut() = Some(Repeat {
        until: Until::Passes,
        times: 3,
        wait_s: 5,
    });
    let build = step(command(2, "Build", "cargo build --release"));
    let steps: Chain<Ready> = chain([
        test,
        group("Ship", [build, step(takes_env(deploy))]),
        step(takes_env(back)).on(When::AnyFailed),
    ]);
    let mut release = offer("Release", "", None);
    release.command.description = "Tests, builds and deploys the app.".into();
    release.command.input_types.clear();
    release.command.chain = Some(Outline {
        stamp: String::new(),
        chain: steps.shown(),
    });
    release
}

/// The words of the text between `start` and the next heading.
fn part(start: &str) -> String {
    let text = text();
    let at = text.find(start).expect("the part is there") + start.len();
    let end = text[at..].find("\n## ").map_or(text.len(), |n| at + n);
    text[at..end].to_string()
}

#[test]
fn the_example_of_a_chain_is_what_the_api_lists() {
    let entry = listed(&release());
    let shown = &examples()[3];
    assert_eq!(keys(shown), keys(&entry));
    for key in ["name", "description", "command", "chain", "runs_on"] {
        assert_eq!(shown[key], entry[key], "{key}");
    }
    let (inputs, real) = (&shown["inputs"], &entry["inputs"]);
    assert_eq!(
        inputs.as_array().unwrap().len(),
        real.as_array().unwrap().len()
    );
    for n in 0..2 {
        assert_eq!(keys(&inputs[n]), keys(&real[n]));
        for key in ["name", "step", "label", "type", "type_name"] {
            assert_eq!(inputs[n][key], real[n][key], "{key}");
        }
    }
}

#[test]
fn the_run_shown_gives_every_step_that_asks_the_value() {
    let part = part("## Run a chain");
    let line = part
        .lines()
        .find(|l| l.contains("-d '{\"command\""))
        .unwrap();
    let body = line.split("-d '").nth(1).unwrap().trim_end_matches('\'');
    let run = RunBody::read(body.as_bytes()).unwrap_or_else(|e| panic!("{e:?}"));
    let given = inputs_for(&release().command, &run.inputs).unwrap();
    let staging = |key: &str| (key.to_string(), "staging".to_string());
    assert_eq!(
        given.values,
        [staging("2.2.INPUT_ENV"), staging("3.INPUT_ENV")]
    );
}

/// The example of a proposal is the chain of the example above it, as a
/// program that read the list writes it.
#[test]
fn the_chain_proposed_is_the_one_listed() {
    fn named(steps: &Chain<Shown>) -> Chain<Named> {
        let name = |c: &Shown| Named::from(c.label.as_str());
        steps.map(|_, c| Ok::<_, ()>(name(c))).unwrap()
    }
    let part = part("## Propose commands");
    let start = part.find("{\"project\":\"garden-planner\",\"name\":\"Release\"");
    let item = &part[start.unwrap()..];
    let item = &item[..item.find("}`").unwrap() + 1];
    let item: Value = serde_json::from_str(item).unwrap_or_else(|e| panic!("{item}: {e}"));
    let item = ItemBody::read(item).unwrap_or_else(|e| panic!("{e}"));
    let WhatBody::NewChain { name, chain, .. } = item.what else {
        panic!("{item:?}");
    };
    let release = release().command;
    assert_eq!(name, release.label);
    assert_eq!(chain, named(&release.chain.unwrap().chain).tidied());
}

/// Changed in one place only, the text would tell programs wrong.
#[test]
fn the_words_and_the_limits_the_text_gives_are_the_ones_in_force() {
    let run = part("## Run a chain");
    let words = When::ALL.map(When::word).into_iter();
    for word in words.chain(Until::ALL.map(Until::word)) {
        assert!(run.contains(&format!("`{word}`")), "{word}");
    }
    let propose = part("## Propose commands");
    let says = |words: String| assert!(propose.contains(&words), "{words}");
    says(format!("from 2 to {MAX_TIMES}, and takes"));
    says(format!("`wait_seconds`, up to {MAX_WAIT_S}."));
    says(format!("at most {MAX_STEPS} steps"));
    says(format!("at most {MAX_DEPTH} deep"));
    says(format!("no step may come to more than {MAX_RUNS} runs"));
    let once: Item<i32> = step(1);
    let twice = |times| chain([once.clone().times(Until::Count, times)]).check_shape();
    assert!(twice(1).is_err() && twice(2).is_ok(), "the text says 2");
}
