//! Which command a program means when it names one: the name as the
//! computers use it now, whatever this one last heard of them.
#![cfg(unix)]

mod api_support;
mod core_support;
mod remote_support;

use api_support::api;
use project_transfer::command_text::CommandText;
use project_transfer::core::{Action, AppCore};
use project_transfer::model::{CommandId, InstanceId};
use remote_support::*;
use serde_json::json;

/// A laptop paired with the sandbox too, which keeps `Token` for it. The
/// host stays the computer the sandbox has selected and so hears from.
fn laptop_with_token(pair: &Pair, dir: &std::path::Path) -> (AppCore, CommandId) {
    let laptop = another(&pair.sandbox, dir);
    let notes = project(&laptop, dir, "notes");
    let token = command(&laptop, notes, "Token", "echo from the laptop");
    let allow = vec![pair.sandbox_id];
    laptop.act(Action::AllowRemoteRuns(notes, token, allow));
    laptop.settle();
    (laptop, token)
}

fn heard_of(sandbox: &AppCore, computer: InstanceId) -> bool {
    sandbox.state().remote_commands.contains_key(&computer)
}

/// Two computers can keep a command of one name. Which one a program
/// means doesn't change because the other is switched off.
#[test]
fn a_silent_computers_run_is_not_handed_to_another_with_its_name() {
    let dirs: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let (dh, ds, dl) = (dirs[0].path(), dirs[1].path(), dirs[2].path());
    let pair = paired_with_api(dh, ds);
    let laptop = another(&pair.sandbox, dl);
    let garden = project(&pair.host, dh, "garden");
    pair.offered(garden, "Token", "echo from the host");
    let notes = project(&laptop, dl, "notes");
    let theirs = command(&laptop, notes, "Token", "echo from the laptop");
    let allow = vec![pair.sandbox_id];
    laptop.act(Action::AllowRemoteRuns(notes, theirs, allow));
    laptop.settle();
    let api = api(&pair.sandbox);
    let (_, list) = api.json("/v1/commands");
    assert_eq!(list["commands"].as_array().unwrap().len(), 2, "{list}");
    let (host, other) = (
        pair.host.state().me.name.clone(),
        laptop.state().me.name.clone(),
    );
    drop(pair.host);
    let (status, answer) = api.run(json!({ "command": "Token" }));
    assert_eq!(status, 409, "{answer}");
    assert!(laptop.state().command_runs.is_empty(), "it ran elsewhere");
    // Said which, each answers for itself.
    let (status, answer) = api.run(json!({ "command": "Token", "computer": other }));
    assert_eq!(
        (status, &answer["stdout"]),
        (200, &json!("from the laptop\n"))
    );
    let (status, answer) = api.run(json!({ "command": "Token", "computer": host }));
    assert_eq!(status, 502, "{answer}");
}

/// The same request gets the same answer, whether or not the sandbox has
/// heard from every computer yet.
#[test]
fn a_name_two_computers_use_is_never_run_on_a_guess() {
    let dirs: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let (dh, ds, dl) = (dirs[0].path(), dirs[1].path(), dirs[2].path());
    let pair = paired_with_api(dh, ds);
    let garden = project(&pair.host, dh, "garden");
    pair.offered(garden, "Token", "echo from the host");
    let (laptop, _) = laptop_with_token(&pair, dl);
    let laptop_id = laptop.state().me.id;
    assert!(!heard_of(&pair.sandbox, laptop_id), "nothing asked it yet");

    let api = api(&pair.sandbox);
    let (status, answer) = api.run(json!({ "command": "Token" }));
    assert_eq!(status, 409, "{answer}");
    assert!(
        pair.host.state().command_runs.is_empty(),
        "it ran on a guess"
    );
    assert!(laptop.state().command_runs.is_empty(), "it ran on a guess");
}

/// What the sandbox last heard can be old: it keeps up with the computer
/// it has selected, not with the others.
#[test]
fn a_name_its_computer_no_longer_uses_is_not_found() {
    let dirs: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let (dh, ds, dl) = (dirs[0].path(), dirs[1].path(), dirs[2].path());
    let pair = paired_with_api(dh, ds);
    let garden = project(&pair.host, dh, "garden");
    let deploy = pair.offered(garden, "Deploy", "echo staging");
    let laptop = another(&pair.sandbox, dl);
    pair.sandbox.act(Action::SelectPeer(laptop.state().me.id));
    pair.sandbox.settle();
    // The host's user renames the command and changes what it does.
    let text = CommandText::new("Deploy production", "echo PRODUCTION");
    pair.host.act(Action::EditCommand(garden, deploy, text));
    pair.host.settle();

    let api = api(&pair.sandbox);
    let (status, answer) = api.run(json!({ "command": "Deploy" }));
    assert_eq!(
        status, 404,
        "it ran a command no longer called that: {answer}"
    );
    assert!(pair.host.state().command_runs.is_empty(), "nothing ran");
}

/// An id means one command, so only the computer that keeps it is asked:
/// a run by id doesn't wait for a computer that is switched off.
#[test]
fn a_run_by_id_asks_only_the_computer_that_keeps_the_command() {
    let dirs: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let (dh, ds, dl) = (dirs[0].path(), dirs[1].path(), dirs[2].path());
    let pair = paired_with_api(dh, ds);
    let garden = project(&pair.host, dh, "garden");
    let deploy = pair.offered(garden, "Deploy", "echo staging");
    let (laptop, _) = laptop_with_token(&pair, dl);
    let laptop_id = laptop.state().me.id;

    let api = api(&pair.sandbox);
    let (status, ran) = api.run(json!({ "command": deploy }));
    assert_eq!(
        (status, &ran["stdout"]),
        (200, &json!("staging\n")),
        "{ran}"
    );
    assert!(!heard_of(&pair.sandbox, laptop_id), "the laptop was asked");
    // By name, every computer is: the laptop might use the name too.
    let (status, ran) = api.run(json!({ "command": "Deploy" }));
    assert_eq!(status, 200, "{ran}");
    assert!(
        heard_of(&pair.sandbox, laptop_id),
        "the laptop was not asked"
    );
}

/// The answer says what ran, by the name its computer gives it now.
#[test]
fn a_run_by_id_names_the_command_as_its_computer_does_now() {
    let dirs: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let (dh, ds, dl) = (dirs[0].path(), dirs[1].path(), dirs[2].path());
    let pair = paired_with_api(dh, ds);
    let garden = project(&pair.host, dh, "garden");
    let deploy = pair.offered(garden, "Deploy", "echo staging");
    let laptop = another(&pair.sandbox, dl);
    pair.sandbox.act(Action::SelectPeer(laptop.state().me.id));
    pair.sandbox.settle();
    let text = CommandText::new("Deploy production", "echo PRODUCTION");
    pair.host.act(Action::EditCommand(garden, deploy, text));
    pair.host.settle();

    let api = api(&pair.sandbox);
    let (status, ran) = api.run(json!({ "command": deploy }));
    assert_eq!(status, 200, "{ran}");
    assert_eq!(ran["stdout"], "PRODUCTION\n");
    assert_eq!(ran["command"], "Deploy production");
}
