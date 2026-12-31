use super::*;
use crate::control::brief;
use crate::control::commands::{Offered, listed};
use crate::control::ends::End;
use crate::control::proposal_body::ProposalBody;
use crate::control::pull::LISTED;
use crate::control::run::{Collected, Ended, RunBody, result};
use crate::input_types::TypedInput;
use crate::protocol::RemoteCommand;
use serde_json::{Value, json};

pub(super) fn text() -> String {
    instructions(&Info {
        url: "http://127.0.0.1:50123",
        file: Path::new("/home/me/.local/share/Project Transfer/control-api.json"),
        computer: "Studio Amber Otter",
    })
}

/// Git for Windows checks text out with CRLF line ends unless told not
/// to, and the help is built in from the checkout as it is.
#[test]
fn a_checkout_with_crlf_line_ends_gives_the_same_help() {
    let info = Info {
        url: "http://127.0.0.1:50123",
        file: Path::new("/home/me/control-api.json"),
        computer: "Studio Amber Otter",
    };
    // On such a checkout the built-in text has them already.
    let lf = TEXT.replace("\r\n", "\n");
    let crlf = lf.replace('\n', "\r\n");
    assert!(crlf.contains("\r\n"));
    let (from_crlf, from_lf) = (fill(&crlf, &info), fill(&lf, &info));
    assert!(!from_crlf.contains('\r'), "a line still ends in CR");
    assert_eq!(from_crlf, from_lf);
}

#[test]
fn the_instructions_are_about_this_copy_of_the_app() {
    let text = text();
    assert!(text.contains("it is called \"Studio Amber Otter\""));
    assert!(text.contains("answers at http://127.0.0.1:50123,"));
    assert!(text.contains("/home/me/.local/share/Project Transfer/control-api.json"));
    // No address but this copy's, and no placeholder left over.
    let here = text.matches("http://127.0.0.1:50123").count();
    assert_eq!(text.matches("http://127.0.0.1:").count(), here, "{text}");
    assert!(!text.contains("{file") && !text.contains("{url}"), "{text}");
}

/// A command line shows to every user of the computer, and the address
/// in an old copy of this text may be another program's by now.
#[test]
fn the_examples_take_the_address_and_the_token_from_the_file() {
    let text = text();
    let calls: Vec<&str> = text.lines().filter(|l| l.contains("curl ")).collect();
    // Not `$path`, which zsh ties to where it finds its commands.
    let piped = "printf 'Authorization: Bearer %s' \"$TOKEN\" | curl -s -H @- \"$URL$route\"";
    assert!(calls.len() == 1 && calls[0].contains(piped), "{calls:#?}");
    let shown = text.lines().filter_map(|l| l.strip_prefix("    api "));
    let shown: Vec<&str> = shown.collect();
    assert!(shown.len() > 9, "{shown:#?}");
    for call in shown {
        assert!(call.trim_start_matches('"').starts_with("/v1/"), "{call}");
    }
    let file = "FILE='/home/me/.local/share/Project Transfer/control-api.json'\n";
    assert!(text.contains(file), "{text}");
}

/// What an example of a call to `path` sends that holds `has`.
pub(super) fn sent(path: &str, has: &str) -> Vec<u8> {
    let start = format!("    api {path} -d '");
    let text = text();
    let line = text
        .lines()
        .find(|l| l.starts_with(&start) && l.contains(has))
        .unwrap_or_else(|| panic!("no call to {path} with {has}"));
    line[start.len()..].trim_end_matches('\'').into()
}

/// Changed in one place only, the text would tell programs wrong.
#[test]
fn the_limits_the_instructions_give_are_the_ones_in_force() {
    use crate::control::commands::ASK_WAIT;
    use crate::control::run::{MOST_SECONDS, OUTPUT_ROOM, TRANSFER_SECONDS};
    use crate::remote_commands::MAX_INPUT_BYTES;
    let text = text();
    let says = |part: String| assert!(text.contains(&part), "{part}");
    says(format!("of at most {} KiB", MAX_INPUT_BYTES / 1024));
    says(format!("`timeout_seconds` is 1 to {MOST_SECONDS}, "));
    says(format!("{TRANSFER_SECONDS} if you leave it out"));
    let default = crate::model::RemoteTimeout::default().duration();
    says(format!("initially {} seconds", default.as_secs()));
    says(format!("more than {} MiB", OUTPUT_ROOM / (1024 * 1024)));
    let wait = ASK_WAIT.as_secs();
    says(format!("can take {wait} seconds to give up on"));
    says(format!("stops at {LISTED} entries"));
    use crate::run_files::{MAX_BYTES, MAX_FILES};
    says(format!(
        "at most {MAX_FILES} files, and {MAX_BYTES} bytes (1 GB) in all"
    ));
    assert_eq!(MAX_BYTES, 1_000_000_000, "the text says 1 GB");
    use crate::scratchpad::{MAX_BYTES as NOTE_BYTES, MAX_NAME_CHARS, MAX_NOTES, files};
    says(format!("one line of up to {MAX_NAME_CHARS} characters"));
    says(format!("`text` up to {} KiB", NOTE_BYTES / 1024));
    says(format!(
        "keeps {MAX_NOTES} notes, each with up to 10,000 files"
    ));
    assert_eq!(
        (files::MAX_ITEMS, files::MAX_BYTES),
        (10_000, 4_000_000_000)
    );
}

/// A text that says too much is read by nobody, or in parts.
#[test]
fn the_instructions_stay_short() {
    let words = TEXT.split_whitespace().count();
    assert!(
        words < 4600,
        "{words} words: say it in fewer, or leave out more"
    );
}

#[test]
fn every_type_is_listed_with_what_fits_it_and_what_does_not() {
    let text = text();
    assert!(!text.contains("{types}"), "{text}");
    for b in BUILTINS {
        let line = format!("- `{}` ({}): {}", b.id, b.name, b.accepts);
        assert!(text.contains(&line), "{line}");
        for example in b.valid.iter().chain(b.invalid) {
            let shown = example.replace('\n', "\\n");
            assert!(example.is_empty() || text.contains(&shown), "{example}");
        }
    }
    assert!(text.contains("- `integer` (Whole number): "), "{text}");
    assert!(text.contains(" Fits: `42`, `-7`, `0`. Doesn't fit: `4.5`,"));
    assert!(text.contains("- `custom`: a type that the other computer's user made"));
}

#[test]
fn the_file_is_quoted_for_a_shell_whatever_its_path_holds() {
    let text = instructions(&Info {
        url: "http://127.0.0.1:50123",
        file: Path::new("/home/o'brien/it's $HOME `x`/control-api.json"),
        computer: "Studio Amber Otter",
    });
    let quoted = "      FILE='/home/o'\\''brien/it'\\''s $HOME `x`/control-api.json'\n";
    assert!(text.contains(quoted), "{text}");
}

#[test]
fn a_name_that_looks_like_a_placeholder_stays_as_typed() {
    let text = instructions(&Info {
        url: "http://127.0.0.1:50123",
        file: Path::new("/home/{computer}/control-api.json"),
        computer: "{url} {file}",
    });
    assert!(text.contains("it is called \"{url} {file}\""), "{text}");
    assert!(text.contains("      /home/{computer}/control-api.json\n"));
}

/// The first example that holds `has`.
pub(super) fn example(has: &str) -> Value {
    let all = examples().into_iter();
    let mut found = all.filter(|e| e.to_string().contains(has));
    found
        .next()
        .unwrap_or_else(|| panic!("no example has {has}"))
}

/// Each indented block of the text that starts with a brace, parsed.
pub(super) fn examples() -> Vec<Value> {
    let text = text();
    let mut blocks: Vec<String> = Vec::new();
    let mut open = false;
    for line in text.lines() {
        let code = line.strip_prefix("    ");
        match code {
            Some(c) if open => blocks.last_mut().unwrap().push_str(c),
            Some(c) if c.starts_with('{') => {
                blocks.push(c.to_string());
                open = true;
            }
            _ => open = false,
        }
    }
    let parsed = |b: &String| serde_json::from_str(b).unwrap_or_else(|e| panic!("{b}: {e}"));
    blocks.iter().map(parsed).collect()
}

pub(super) fn keys(v: &Value) -> Vec<String> {
    v.as_object().unwrap().keys().cloned().collect()
}

/// This computer, and the one the help's examples ask.
pub(super) fn ends() -> (End, End) {
    let end = |id, name: &str| End {
        id: uuid::Uuid::from_u128(id),
        name: name.into(),
    };
    (end(1, "Studio Amber Otter"), end(0, "Desktop Swift Heron"))
}

pub(super) fn offer(label: &str, line: &str, builtin: Option<&str>) -> Offered {
    let input_types = match builtin {
        Some(_) => Vec::new(),
        None => vec![TypedInput {
            var: "INPUT_ENVIRONMENT".into(),
            kind: InputType::builtin("name"),
        }],
    };
    Offered {
        computer: uuid::Uuid::nil(),
        computer_name: "Desktop Swift Heron".into(),
        command: RemoteCommand {
            gated: false,
            project: uuid::Uuid::nil(),
            project_name: "garden-planner".into(),
            id: uuid::Uuid::nil(),
            label: label.into(),
            line: line.into(),
            description: String::new(),
            input_types,
            os: crate::model::Os::MacOs,
            builtin: builtin.map(String::from),
            app: None,
            chain: None,
        },
    }
}

/// With the fields the API really answers with, so the two can't drift
/// apart.
#[test]
fn the_examples_are_json_a_program_could_send_and_get() {
    let blocks = examples();
    let proposals: Vec<_> = blocks.iter().filter(|b| !b["items"].is_null()).collect();
    let proposals = proposals.iter().filter(|b| b["state"].is_null());
    for proposal in proposals.clone() {
        let body = serde_json::to_vec(proposal).unwrap();
        let body = ProposalBody::read(&body).unwrap_or_else(|_| panic!("{proposal}"));
        assert_eq!(body.items.len(), 2);
    }
    assert_eq!(proposals.count(), 2);
    let actions: Vec<_> = blocks
        .iter()
        .filter(|b| b["project"] == "garden-planner")
        .filter_map(|b| b["action"].as_str())
        .collect();
    assert_eq!(
        actions,
        [
            "create", "move", "move", "rename", "reorder", "sort", "delete"
        ]
    );
    let cmd = offer("Token", "./scripts/token.sh \"$INPUT_ENVIRONMENT\"", None);
    let silent = [json!({ "computer": "Laptop Quiet Finch" })];
    let mut release = cmd.clone();
    release.command.label = "Release".into();
    release.command.gated = true;
    let mut token = cmd.clone();
    token.command.label = "API token".into();
    let mut names = brief::commands([token, release].iter(), &silent);
    names["proposal_preferences"] = json!([cmd.computer_name]);
    assert_eq!(example("\"unreachable\""), names);
    let list = &example("\"preferences\"");
    let parts = ["commands", "proposal_preferences", "unreachable"];
    assert_eq!(keys(list), parts);
    assert_eq!(keys(&list["commands"][0]), keys(&listed(&cmd)));
    // The input, word for word: what a type takes is said in one place.
    let shown = &list["commands"][0];
    assert_eq!(shown["command"], cmd.command.line);
    assert_eq!(shown["inputs"], listed(&cmd)["inputs"]);
    assert!(RunBody::read(&sent("/v1/run", "API token")).is_ok());
    let out = Collected::with_room(8);
    let answer = result(&cmd, &out, &Ended::TimedOut, Default::default());
    assert_eq!(keys(&example("\"command_id\"")), keys(&answer));
}

/// A step in a chain's answer, which stands in the text.
#[test]
fn the_example_of_a_step_has_what_an_answer_gives() {
    let text = text();
    let start = r#"{"step": "2.2", "run": "Deploy", "try""#;
    let shown = &text[text.find(start).unwrap()..];
    let shown = shown.split('`').next().unwrap();
    let step: crate::protocol::StepRun = serde_json::from_str(shown).unwrap();
    let shown: Value = serde_json::from_str(shown).unwrap();
    assert_eq!(serde_json::to_value(&step).unwrap(), shown);
}

/// A run with files is sent as any run is.
#[test]
fn the_example_of_files_is_a_run_a_program_could_send() {
    let body = sent("/v1/run", "INPUT_SCREENSHOTS");
    let run = RunBody::read(&body).unwrap_or_else(|e| panic!("{e:?}"));
    let shots = &run.inputs["INPUT_SCREENSHOTS"];
    assert!(
        shots.as_array().is_some_and(|all| all.len() == 2),
        "{shots}"
    );
}
