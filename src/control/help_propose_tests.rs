//! The help's part on proposing commands, held to what the API reads and
//! answers.

use super::tests::{keys, text};
use crate::command_text::MAX_COMMAND_DESCRIPTION_CHARS;
use crate::control::proposal_body::{ProposalBody, WhatBody};
use crate::control::proposal_find::{There, find, problems_reply};
use crate::control::proposal_item::ItemBody;
use crate::control::proposal_said::{answer, later, taken};
use crate::model::Os;
use crate::proposals::{
    ASK_AGAIN_SECS, KEEP_DECIDED_MS, Later, MAX_ITEMS, MAX_LABEL_CHARS, MAX_REASON_CHARS,
    MAX_TEXT_BYTES, PER_HOUR, Sent, SentItem, State,
};
use crate::protocol::{ProjectSummary, RemoteCommand};
use serde_json::Value;
use uuid::Uuid;

const PROPOSAL: Uuid = Uuid::from_u128(0x3c6f9a42_8d1e_4b7a_a5f0_2e9d7c1b8a64);
const TOKEN: Uuid = Uuid::from_u128(0x6f1c2a9e_5b7d_4c3a_9e21_0d4f8a7b6c55);
const GARDEN: Uuid = Uuid::from_u128(9);
const DESKTOP: &str = "Desktop Swift Heron";

/// The part of the help on proposals.
fn part() -> String {
    let text = text();
    let start = text.find("## Propose commands").expect("the part is there");
    let end = start + text[start..].find("\n## Command groups").unwrap();
    text[start..end].to_string()
}

/// The one line of the part that holds `has`, as JSON.
fn line_with(has: &str) -> Value {
    let part = part();
    let line = part.lines().find(|l| l.contains(has)).unwrap();
    serde_json::from_str(line.trim()).unwrap_or_else(|e| panic!("{line}: {e}"))
}

/// The answer to a proposal, which the part shows over several lines.
fn shown_answer() -> Value {
    let part = part();
    let lines: Vec<&str> = part.lines().collect();
    let start = lines.iter().position(|l| *l == "    {").unwrap();
    let end = start + lines[start..].iter().position(|l| *l == "    }").unwrap();
    let block: String = lines[start..=end].concat();
    serde_json::from_str(&block).unwrap_or_else(|e| panic!("{block}: {e}"))
}

/// What the example's computer says of itself: garden-planner, where it
/// runs `API token` for this computer.
fn there<'a>(projects: &'a [ProjectSummary], offered: &'a [RemoteCommand]) -> There<'a> {
    There {
        name: DESKTOP,
        projects,
        offered,
        both: Some(&[]),
        options: true,
        reasons: true,
        project_edits: true,
    }
}

fn garden() -> Vec<ProjectSummary> {
    vec![ProjectSummary {
        id: GARDEN,
        name: "garden-planner".into(),
    }]
}

fn token() -> Vec<RemoteCommand> {
    vec![RemoteCommand {
        gated: false,
        project: GARDEN,
        project_name: "garden-planner".into(),
        id: TOKEN,
        label: "API token".into(),
        line: "./scripts/token.sh \"$INPUT_ENVIRONMENT\"".into(),
        description: String::new(),
        input_types: Vec::new(),
        os: Os::MacOs,
        builtin: None,
        app: None,
        chain: None,
    }]
}

fn example() -> ProposalBody {
    let body = line_with("{\"computer\"");
    ProposalBody::read(&serde_json::to_vec(&body).unwrap()).unwrap_or_else(|r| {
        panic!("{}", String::from_utf8_lossy(&r.body));
    })
}

/// The example as this computer keeps it once the other has it.
fn sent(items: Vec<SentItem>) -> Sent {
    Sent {
        id: PROPOSAL,
        to: Uuid::nil(),
        to_name: DESKTOP.into(),
        at_ms: 1_765_406_400_000,
        items,
        reply: String::new(),
        heard_at_ms: None,
        done_at_ms: None,
        gone: false,
        unpaired: false,
    }
}

#[test]
fn the_example_is_a_proposal_a_program_could_send() {
    let body = example();
    assert_eq!(body.computer.as_deref(), Some(DESKTOP));
    let WhatBody::New { name, inputs, .. } = &body.items[0].what else {
        panic!("{:?}", body.items[0]);
    };
    assert_eq!(name, "Tag release");
    assert_eq!(inputs, &[("INPUT_VERSION".to_string(), "line".to_string())]);
    assert!(
        matches!(&body.items[1].what, WhatBody::Change { change, .. } if change == "API token")
    );
}

#[test]
fn the_answer_shown_is_the_one_the_api_gives() {
    let (projects, offered) = (garden(), token());
    let found = find(&example().items, &there(&projects, &offered)).unwrap();
    let s = sent(found.into_iter().map(|(_, kept)| kept).collect());
    let mut real = answer(&s, None);
    real["stdout"] = taken(&s).into();
    let shown = shown_answer();
    assert_eq!(keys(&shown), keys(&real));
    for (one, real_one) in shown["items"]
        .as_array()
        .unwrap()
        .iter()
        .zip(real["items"].as_array().unwrap())
    {
        assert_eq!(keys(one), keys(real_one));
        for key in ["kind", "project", "name", "command_id", "state"] {
            assert_eq!(one[key], real_one[key], "{key}");
        }
    }
    for key in ["id", "computer", "state", "reply", "asked_now", "stdout"] {
        assert_eq!(shown[key], real[key], "{key}");
    }
    assert_eq!(shown["ask_again_seconds"], ASK_AGAIN_SECS);
}

/// What a refusal holds, by the names the part gives.
#[test]
fn a_refusal_names_each_item_and_the_proposal_that_waits() {
    let part = part();
    let mut body = example();
    let WhatBody::Change { change, .. } = &mut body.items[1].what else {
        panic!("the second item is a change");
    };
    *change = "API tokens".into();
    let (projects, offered) = (garden(), token());
    let problems = find(&body.items, &there(&projects, &offered)).unwrap_err();
    let reply = problems_reply("Nothing was proposed:", &problems, &body.items);
    let real: Value = serde_json::from_slice(&reply.body).unwrap();
    assert_eq!(
        (reply.status, keys(&real)),
        (400, vec!["error".into(), "problems".into()])
    );
    assert_eq!(real["problems"][0]["item"], 1, "counted from 0");
    assert!(part.contains("`problems`, by its place in `items` from 0"));
    let waits = Later::Waiting {
        id: PROPOSAL,
        retry_after_s: ASK_AGAIN_SECS,
    };
    let reply = later(
        &waits.reason(DESKTOP),
        waits.retry_after_s(),
        Some(PROPOSAL),
    );
    let real: Value = serde_json::from_slice(&reply.body).unwrap();
    assert_eq!(reply.status, 429);
    assert_eq!(real["waiting_proposal"], PROPOSAL.to_string());
    assert!(part.contains("the one that waits in `waiting_proposal`"));
}

/// Each option as the part writes it, on a new command, and the ones a
/// change takes.
#[test]
fn the_options_shown_are_ones_the_api_reads() {
    let part = part();
    let (_, options) = part.split_once("Options, for a new command").unwrap();
    let shown = options.lines().filter_map(|l| l.strip_prefix("- `"));
    let shown: Vec<&str> = shown
        .take_while(|l| l.starts_with('"'))
        .map(|l| l.split('`').next().unwrap())
        .collect();
    let read = |given: &str| {
        let item = format!("{{\"project\": \"garden-planner\", {given}}}");
        ItemBody::read(serde_json::from_str(&item).unwrap_or_else(|e| panic!("{item}: {e}")))
    };
    let new = "\"name\": \"Lint\", \"command\": \"cargo clippy\"";
    let all = read(&format!("{new}, {}", shown.join(", "))).unwrap();
    let o = &all.options;
    let run = o.approval && o.hidden && o.no_direct;
    assert!(run && o.group == "Build > Release", "{o:?}");
    assert_eq!(o.every_s.map(|s| s.get()), Some(60));
    assert_eq!(shown.len(), 5, "{shown:?}");
    let change = "\"change\": \"API token\", \"reason\": \"Safer.\"";
    let taken = |option: &&&str| read(&format!("{change}, {option}")).is_ok();
    assert_eq!(shown.iter().filter(taken).count(), 3);
    assert!(part.contains("A change takes the first three, "));
}

/// The rules the help proposes, as the API reads them.
#[test]
fn the_ignore_rules_shown_are_ones_the_api_reads() {
    let item = super::tests::example("\"ignores\"");
    let item = ItemBody::read(item).unwrap_or_else(|e| panic!("{e}"));
    let WhatBody::Ignores(edit) = item.what else {
        panic!("{item:?}");
    };
    assert_eq!((edit.add.len(), edit.remove.len()), (2, 1));
}

/// Changed in one place only, the text would tell programs wrong.
#[test]
fn the_limits_the_part_gives_are_the_ones_in_force() {
    let part = part();
    let says = |words: String| assert!(part.contains(&words), "{words}");
    says(format!("`items`: 1 to {MAX_ITEMS}."));
    says(format!("at most {PER_HOUR} in an hour"));
    says(format!("at most {MAX_REASON_CHARS} characters"));
    says(format!("a script of at most {} KiB", MAX_TEXT_BYTES / 1024));
    use crate::proposals::ignores::MAX_RULES;
    assert!(text().contains(&format!("An item takes up to {MAX_RULES}.")));
    says(format!("one line of at most {MAX_LABEL_CHARS} characters"));
    says(format!(
        "`description`: at most {MAX_COMMAND_DESCRIPTION_CHARS}."
    ));
    says(format!("no more than once every {ASK_AGAIN_SECS} seconds"));
    assert_eq!(KEEP_DECIDED_MS, 24 * 60 * 60 * 1000, "the text says a day");
}

/// What the part says of characters is what the rules and the sheet do.
#[test]
fn what_the_part_says_of_characters_holds() {
    use crate::proposals::fold::{Reader, fold};
    use crate::proposals::text::{label, reason};
    let part = part();
    let says = |words: &str| assert!(part.contains(words), "{words}");
    says("Names and reasons can't hold one that shows nothing");
    for hides in ['\u{200B}', '\u{200F}', '\u{E000}', '\u{0378}'] {
        assert!(label(&format!("Lint{hides}")).is_some(), "{hides:?}");
        assert!(
            reason(&format!("Lints.{hides}"), true).is_some(),
            "{hides:?}"
        );
    }
    says("such as ‹U+201D› for a curly quote");
    let quoted = fold("echo \u{201D}a", Reader::Shell)[0].text();
    assert_eq!(quoted, "echo ‹U+201D›a");
    says("which no other command of the project has or reads like");
    assert!(crate::proposals::alike("D\u{0435}ploy", "Deploy"));
}

/// Each state an answer can give is in the part.
#[test]
fn the_part_names_the_states_as_they_are() {
    let part = part();
    let (projects, offered) = (garden(), token());
    let found = find(&example().items, &there(&projects, &offered)).unwrap();
    let mut s = sent(found.into_iter().map(|(_, kept)| kept).collect());
    let command = Uuid::from_u128(7);
    for state in [
        State::Waiting,
        State::Accepted { command },
        State::Rejected,
        State::Withdrawn,
        State::TurnedAway,
    ] {
        s.items[0].state = state;
        let real = answer(&s, None);
        let word = real["items"][0]["state"].as_str().unwrap();
        assert!(part.contains(&format!("`{word}`")), "{word}");
    }
    s.items[1].state = State::Rejected;
    s.items[0].state = State::Accepted { command };
    let mut said = "`state` is `waiting` while one waits".to_string();
    said += &format!(", then `{}`", s.word());
    for (all, joined) in [(State::Withdrawn, ", or"), (State::TurnedAway, " or")] {
        s.items.iter_mut().for_each(|i| i.state = all);
        said += &format!("{joined} `{}`", s.word());
    }
    s.gone = true;
    said += &format!(" where all are, and a day later `{}`", s.word());
    assert!(part.contains(&said), "{said}");
}
