//! The help's part on proposing commands, held to what the API reads and
//! answers.

use super::tests::{keys, text};
use crate::command_text::MAX_COMMAND_DESCRIPTION_CHARS;
use crate::control::proposal_body::{ProposalBody, WhatBody};
use crate::control::proposal_find::{There, find, problems_reply};
use crate::control::proposal_said::{answer, later, stdout, taken};
use crate::model::Os;
use crate::proposals::{
    ASK_AGAIN_SECS, KEEP_DECIDED_MS, Later, MAX_ITEMS, MAX_LABEL_CHARS, MAX_NOTE_CHARS,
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
    let end = start + text[start..].find("## Worth knowing").unwrap();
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

#[test]
fn an_item_naming_what_is_not_there_is_refused_as_shown() {
    let shown = line_with("\"problems\"");
    let mut body = example();
    let WhatBody::Change { change, .. } = &mut body.items[1].what else {
        panic!("the second item is a change");
    };
    *change = "API tokens".into();
    let (projects, offered) = (garden(), token());
    let problems = find(&body.items, &there(&projects, &offered)).unwrap_err();
    let lead = "Nothing was proposed, as not every item names what is there.";
    let reply = problems_reply(lead, &problems, &body.items);
    assert_eq!(reply.status, 400);
    let real: Value = serde_json::from_slice(&reply.body).unwrap();
    assert_eq!(shown, real);
}

#[test]
fn the_limit_shown_is_the_answer_a_waiting_proposal_gets() {
    let shown = line_with("\"retry_after_seconds\"");
    let waits = Later::Waiting {
        id: PROPOSAL,
        retry_after_s: ASK_AGAIN_SECS,
    };
    let reply = later(
        &waits.reason(DESKTOP),
        waits.retry_after_s(),
        Some(PROPOSAL),
    );
    assert_eq!(reply.status, 429);
    let real: Value = serde_json::from_slice(&reply.body).unwrap();
    assert_eq!(shown, real);
}

#[test]
fn the_decided_answer_reads_as_shown() {
    let (projects, offered) = (garden(), token());
    let found = find(&example().items, &there(&projects, &offered)).unwrap();
    let mut s = sent(found.into_iter().map(|(_, kept)| kept).collect());
    s.items[0].state = State::Accepted {
        command: Uuid::from_u128(7),
    };
    s.items[1].state = State::Rejected;
    s.reply = "Keep the production token; I rotated it.".into();
    let part = part();
    let at = part
        .lines()
        .position(|l| l.ends_with("`stdout` reads:"))
        .unwrap();
    let shown = part.lines().nth(at + 2).unwrap().trim();
    assert_eq!(shown, stdout(&s));
}

/// Changed in one place only, the text would tell programs wrong.
#[test]
fn the_limits_the_part_gives_are_the_ones_in_force() {
    let part = part();
    let says = |words: String| assert!(part.contains(&words), "{words}");
    says(format!("`items`: 1 to {MAX_ITEMS}."));
    says(format!("at most {PER_HOUR} in an hour"));
    says(format!("at most {MAX_NOTE_CHARS} characters"));
    says(format!("At most {} KiB.", MAX_TEXT_BYTES / 1024));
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
    use crate::proposals::MAX_MARKS;
    use crate::proposals::alike;
    use crate::proposals::fold::{EMPTY_LINES, Reader, SAME, SPACES, fold};
    use crate::proposals::text::{label, line, note};
    let part = part();
    let says = |words: &str| assert!(part.contains(words), "{words}");
    says("such as a Cyrillic е for an e");
    assert!(
        alike("D\u{0435}ploy", "Deploy"),
        "a Cyrillic е reads as an e"
    );
    assert!(alike("deploy", "Deploy"), "case counts as one");
    for hides in ['\u{200B}', '\u{200F}', '\u{E000}', '\u{0378}'] {
        assert!(label(&format!("Lint{hides}")).is_some(), "{hides:?}");
        assert!(note(&format!("Lints.{hides}"), true).is_some(), "{hides:?}");
        assert!(line(&format!("make{hides} lint")).is_none(), "{hides:?}");
    }
    says("such as ‹U+200B›");
    assert_eq!(fold("a\u{200B}b", Reader::Person)[0].text(), "a‹U+200B›b");
    says(
        "three or more empty lines, twenty or more spaces and tabs in a row, forty or more of \
         any other character in a row, and the marks past 2 on one character",
    );
    assert_eq!(
        (EMPTY_LINES, SPACES, SAME, MAX_MARKS),
        (3, 20, 40, 2),
        "the text says three, twenty, forty and 2"
    );
    says("no more than 2 marks, such as accents, on one character");
    assert!(label("Lint\u{301}\u{301}\u{301}").is_some());
    says("such as ‹U+201D› for a curly quote");
    says("or ‹U+0430› for a Cyrillic а");
    let quoted = fold("echo \u{201D}a\u{430}", Reader::Shell)[0].text();
    assert_eq!(quoted, "echo ‹U+201D›a‹U+0430›");
    says("in the spaces between words, in accents");
    says("or the small capital U+1D05 for a D");
    assert!(
        alike("Deploy  app", "deploy \u{E1}pp"),
        "spaces and accents"
    );
    assert!(alike("\u{1D05}eploy", "Deploy"), "a small capital");
}

/// The time to wait is in the header too, and an item turned away and a
/// proposal no longer paired read as the part says.
#[test]
fn the_part_says_the_header_and_the_states_as_they_are() {
    let part = part();
    assert!(part.contains("as the `Retry-After` header does"));
    let reply = later("Wait.", ASK_AGAIN_SECS, None);
    assert_eq!(reply.retry_after, Some(ASK_AGAIN_SECS));
    let (projects, offered) = (garden(), token());
    let found = find(&example().items, &there(&projects, &offered)).unwrap();
    let mut s = sent(found.into_iter().map(|(_, kept)| kept).collect());
    for i in &mut s.items {
        i.state = State::TurnedAway;
    }
    assert_eq!(answer(&s, None)["items"][0]["state"], "turned_away");
    assert_eq!(s.word(), "turned_away");
    assert!(part.contains("`withdrawn` or `turned_away` when every item was"));
    s.gone = true;
    s.unpaired = true;
    assert_eq!(s.word(), "gone");
    assert!(stdout(&s).contains("this computer stopped asking about it"));
    assert!(part.contains("Once it is `gone`, this computer stops asking"));
}
