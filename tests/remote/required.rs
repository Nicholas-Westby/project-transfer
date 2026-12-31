//! Required inputs end to end: the computer that keeps a command or a
//! chain runs none of it without an answer, whoever asks and however, and
//! a program on the asking computer is told which inputs need one.

use crate::api_support::api;
use crate::chain_support::{chain, step};
use crate::core_support::wait;
use crate::remote_support::*;
use project_transfer::command_text::CommandText;
use project_transfer::core::{Action, RunStatus};
use project_transfer::input_types::{InputType, TypedInput};
use project_transfer::model::{CommandId, ProjectId};
use serde_json::json;

/// Prints its notes, which it must have, and a tag, which may be empty.
fn publish() -> CommandText {
    CommandText::new("Publish", "echo \"$INPUT_NOTES\"; echo \"$INPUT_TAG\"").typed(vec![
        TypedInput {
            var: "INPUT_NOTES".into(),
            kind: InputType::builtin("text").required(),
        },
    ])
}

/// Waits for the host to turn a run of `command` away for `why`: the run
/// before it may have ended the same way.
fn refused(pair: &Pair, garden: ProjectId, command: CommandId, why: &str) {
    wait(&pair.sandbox, why, |s| {
        s.remote_runs
            .get(&(pair.host_id, garden, command))
            .is_some_and(|r| matches!(&r.status, RunStatus::Failed(t) if t.ends_with(why)))
    });
    let run = pair.finished(command);
    assert!(run.lines.is_empty(), "it ran: {run:?}");
}

#[test]
fn the_computer_that_runs_a_command_takes_no_blank_for_an_answer() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let publish = pair.offered_with(garden, publish());
    // Sent straight from the sandbox's core, as a changed copy of the app
    // could: nothing on the asking side is in the way.
    for (notes, why) in [
        ("", "`Publish` did not run: Notes must not be left empty."),
        (
            "  ",
            "`Publish` did not run: Notes must not be left empty. It has nothing to read in it.",
        ),
    ] {
        let given = [("INPUT_NOTES", notes), ("INPUT_TAG", "v2")];
        pair.run(garden, publish, &given);
        refused(&pair, garden, publish, why);
    }
    assert!(pair.host.state().command_runs.is_empty());
    // The other one may be empty.
    let given = [("INPUT_NOTES", "Fixes"), ("INPUT_TAG", "")];
    pair.run(garden, publish, &given);
    let run = pair.finished(publish);
    assert_eq!(run.status, RunStatus::Exited(Some(0)), "{run:?}");
    assert_eq!(printed(&run)[0], (false, "Fixes"));
}

/// Its user isn't asked to approve what couldn't run, and no step of a
/// chain starts when a later one lacks an answer.
#[test]
fn nothing_is_asked_or_started_for_a_run_that_lacks_an_answer() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let id = pair.offered_with(garden, publish());
    pair.host.act(Action::EditRemote(
        garden,
        id,
        publish(),
        vec![pair.sandbox_id],
        true,
    ));
    pair.host.settle();
    pair.run(garden, id, &[("INPUT_NOTES", ""), ("INPUT_TAG", "v2")]);
    refused(&pair, garden, id, "Notes must not be left empty.");
    assert!(pair.host.state().approvals.is_empty());

    let build = command(&pair.host, garden, "Build", "echo built");
    let release = pair.offered_chain(garden, "Release", chain([step(build), step(id)]));
    let given = [("2.INPUT_NOTES", ""), ("2.INPUT_TAG", "v2")];
    pair.run(garden, release, &given);
    let why = "`Release` did not run. Step 2, `Publish`: Notes must not be left empty.";
    refused(&pair, garden, release, why);
    assert!(pair.host.state().approvals.is_empty());
    assert!(pair.host.state().command_runs.is_empty());
}

#[test]
fn a_program_is_told_which_inputs_need_an_answer_and_of_one_without() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let publish = pair.offered_with(garden, publish());
    let api = api(&pair.sandbox);
    let (status, list) = api.json("/v1/commands");
    assert_eq!(status, 200);
    let inputs = &list["commands"][0]["inputs"];
    assert_eq!(inputs[0]["name"], "INPUT_NOTES");
    assert_eq!(inputs[0]["required"], true);
    assert_eq!(inputs[1]["required"], false);

    let (status, refused) = api.run(json!({
        "command": publish,
        "inputs": { "notes": " ", "tag": "" },
    }));
    assert_eq!(status, 400, "{refused}");
    assert_eq!(
        refused["error"],
        "The value for INPUT_NOTES must not be left empty. It has nothing to read in it. GET \
         /v1/commands?command=<its name or id> lists what each input takes."
    );
    // Said by this computer, before the host was asked anything.
    assert!(!said(&pair.host, "must not be left empty"));
    let (status, ran) = api.run(json!({
        "command": publish,
        "inputs": { "notes": "Fixes", "tag": "" },
    }));
    assert_eq!(status, 200, "{ran}");
    assert_eq!(ran["exit_code"], 0);
}
