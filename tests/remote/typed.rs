//! Typed inputs end to end: the computer that keeps a command holds every
//! value to its input's type, whoever asks and however, and a program on
//! the asking computer is told what each input takes.
#![cfg(unix)]

use crate::api_support::api;
use crate::core_support::wait;
use crate::remote_support::*;
use project_transfer::command_text::CommandText;
use project_transfer::core::RunStatus;
use project_transfer::input_types::{InputType, TypedInput};
use serde_json::json;

fn typed(var: &str, id: &str) -> TypedInput {
    TypedInput {
        var: var.into(),
        kind: InputType::builtin(id),
    }
}

/// Prints the file it is given, from the project folder.
fn show() -> CommandText {
    CommandText::new("Show", "echo \"n=$INPUT_COUNT\"; cat \"$INPUT_FILE\"").typed(vec![
        typed("INPUT_COUNT", "integer"),
        typed("INPUT_FILE", "path"),
    ])
}

#[test]
fn the_computer_that_runs_a_command_refuses_a_value_that_does_not_fit() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let folder = dh.path().join("src/garden");
    std::fs::write(folder.join("notes.txt"), "from the garden\n").unwrap();
    // Beside the folder, and reachable from it through a link.
    std::fs::write(dh.path().join("secret.txt"), "not yours\n").unwrap();
    std::os::unix::fs::symlink(dh.path(), folder.join("up")).unwrap();
    let show = pair.offered_with(garden, show());

    // The sandbox is told what each input takes.
    let known = pair.sandbox.state().remote_commands[&pair.host_id].clone();
    assert_eq!(
        known[0].input_types,
        [typed("INPUT_COUNT", "integer"), typed("INPUT_FILE", "path")]
    );

    // Sent straight from the sandbox's core, as a changed copy of the app
    // could: nothing on the asking side is in the way.
    for (count, file, why) in [
        (
            "1; cat ../secret.txt",
            "notes.txt",
            "Count must be a whole number, such as 42.",
        ),
        (
            "1",
            "../secret.txt",
            "File must be a path in the project folder, such as data/report.csv. It steps out \
             of a folder with \"..\".",
        ),
        (
            "1",
            "up/secret.txt",
            "File must be a path in the project folder, such as data/report.csv. It passes \
             through a link that leads out of the folder.",
        ),
    ] {
        pair.run(
            garden,
            show,
            &[("INPUT_COUNT", count), ("INPUT_FILE", file)],
        );
        // The run before this one failed too, so wait for this one's words.
        let refusal = format!("`Show` did not run: {why}");
        wait(&pair.sandbox, "the host's refusal", |s| {
            s.remote_runs
                .get(&(pair.host_id, garden, show))
                .is_some_and(|r| matches!(&r.status, RunStatus::Failed(t) if t.contains(&refusal)))
        });
        let run = pair.finished(show);
        assert!(run.lines.is_empty(), "{count:?} {file:?} ran: {run:?}");
    }
    // Nothing ran on the host, and its user reads why, without the values.
    assert!(pair.host.state().command_runs.is_empty());
    wait(&pair.host, "the host to say what it refused", |s| {
        s.activity
            .iter()
            .any(|l| l.text.contains("Count must be a whole number"))
    });
    assert!(!said(&pair.host, "secret.txt"));

    pair.run(
        garden,
        show,
        &[("INPUT_COUNT", "7"), ("INPUT_FILE", "notes.txt")],
    );
    wait(&pair.sandbox, "the run that fits to end", |s| {
        s.remote_runs
            .get(&(pair.host_id, garden, show))
            .is_some_and(|r| r.status == RunStatus::Exited(Some(0)))
    });
    let run = pair.finished(show);
    assert_eq!(printed(&run), [(false, "n=7"), (false, "from the garden")]);
}

#[test]
fn a_program_is_told_what_each_input_takes_and_when_a_value_does_not_fit() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let folder = dh.path().join("src/garden");
    std::fs::write(folder.join("notes.txt"), "from the garden\n").unwrap();
    std::fs::write(dh.path().join("secret.txt"), "not yours\n").unwrap();
    std::os::unix::fs::symlink(dh.path(), folder.join("up")).unwrap();
    let show = pair.offered_with(garden, show());
    let api = api(&pair.sandbox);

    let (status, list) = api.json("/v1/commands");
    assert_eq!(status, 200);
    let inputs = &list["commands"][0]["inputs"];
    assert_eq!(inputs[0]["name"], "INPUT_COUNT");
    assert_eq!(inputs[0]["type"], "integer");
    assert_eq!(inputs[0]["type_name"], "Whole number");
    assert_eq!(inputs[0]["valid"], json!(["42", "-7", "0"]));
    assert_eq!(inputs[0]["invalid"][0], "4.5");
    assert_eq!(inputs[1]["type"], "path");
    assert!(
        inputs[1]["accepts"]
            .as_str()
            .unwrap()
            .contains("under the folder the command runs in")
    );

    let (status, refused) = api.run(json!({
        "command": show,
        "inputs": { "count": "seven", "file": "notes.txt" },
    }));
    assert_eq!(status, 400, "{refused}");
    assert_eq!(
        refused["error"],
        "The value for INPUT_COUNT must be a whole number, such as 42. GET /v1/commands?command=<its name or id> lists \
         what each input takes."
    );
    // Said by this computer, before the host was asked anything.
    assert!(!said(&pair.host, "Count must be"));

    // Where a path leads is for the computer with the folder to say.
    let (status, refused) = api.run(json!({
        "command": show,
        "inputs": { "count": "7", "file": "up/secret.txt" },
    }));
    assert_eq!(status, 502, "{refused}");
    let why = refused["error"].as_str().unwrap();
    assert!(
        why.contains("File must be a path in the project folder")
            && why.contains("It passes through a link that leads out of the folder."),
        "{why}"
    );

    let (status, ran) = api.run(json!({
        "command": show,
        "inputs": { "count": "7", "file": "notes.txt" },
    }));
    assert_eq!(status, 200, "{ran}");
    assert_eq!(ran["exit_code"], 0);
    assert_eq!(ran["stdout"], "n=7\nfrom the garden\n");
}
