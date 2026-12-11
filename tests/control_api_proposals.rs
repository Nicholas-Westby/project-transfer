//! A program on the sandbox proposes commands to the host through the
//! control API. Nothing changes on the host until its user accepts, and
//! then what runs is what they accepted.
#![cfg(unix)]

mod api_support;
mod core_support;
mod proposal_support;
mod remote_support;

use api_support::api;
use core_support::wait;
use project_transfer::core::Action;
use project_transfer::input_types::CustomType;
use proposal_support::*;
use remote_support::*;
use serde_json::json;
use uuid::Uuid;

#[test]
fn a_program_proposes_a_command_the_user_accepts_and_then_it_runs() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let host = pair.host.state().me.name.clone();
    let api = api(&pair.sandbox);

    let (status, answer) = propose(
        &api,
        json!({"items": [{
            "project": "garden",
            "name": "Tag release",
            "command": "echo \"tagged v$INPUT_VERSION\"",
            "description": "Tags the release.",
            "inputs": {"VERSION": "line"},
            "note": "For the release script.",
        }]}),
    );
    assert_eq!(status, 202, "{answer}");
    let id = answer["id"].as_str().unwrap().to_string();
    assert_eq!(answer["state"], "waiting");
    assert_eq!(answer["computer"], host.as_str());
    let item = &answer["items"][0];
    assert_eq!(
        (&item["kind"], &item["name"], &item["state"]),
        (&json!("new"), &json!("Tag release"), &json!("waiting"))
    );
    assert_eq!(item["command_id"], json!(null));
    let stdout = answer["stdout"].as_str().unwrap();
    assert!(
        stdout.starts_with(&format!(
            "{host}'s user now sees what was proposed and accepts or rejects it."
        )),
        "{stdout}"
    );
    assert!(
        stdout.contains(&format!("GET /v1/proposals/{id} says")),
        "{stdout}"
    );
    assert!(said(&pair.sandbox, "proposed a new command to"));

    // On the host it waits for its user, and nothing changed yet.
    let r = waiting(&pair.host);
    assert_eq!((r.from, r.items.len()), (pair.sandbox_id, 1));
    assert!(r.arrived_now, "news, which the window chimes for");
    assert_eq!(named(&pair.host, garden, "Tag release"), None);
    let (status, _) = api.run(json!({ "command": "Tag release" }));
    assert_eq!(status, 404);
    let now = asked(&api, &id);
    assert_eq!(
        (&now["state"], &now["asked_now"]),
        (&json!("waiting"), &json!(true))
    );
    assert_eq!(now["ask_again_seconds"], 30);

    decide(&pair.host, &r, &[0], "");
    assert!(pair.host.state().proposals.is_empty(), "nothing waits");
    let made = named(&pair.host, garden, "Tag release").expect("the command");
    assert_eq!(runs_for(&pair.host, garden, made), vec![pair.sandbox_id]);

    let now = asked(&api, &id);
    assert_eq!(now["state"], "decided", "{now}");
    assert_eq!(now["items"][0]["state"], "accepted");
    assert_eq!(now["items"][0]["command_id"], json!(made));
    assert_eq!(now.get("ask_again_seconds"), None);
    assert_eq!(
        now["stdout"],
        format!(
            "{host}'s user accepted `Tag release`. What was accepted is in GET /v1/commands \
             now, and runs like any other command."
        )
    );
    assert!(said(
        &pair.sandbox,
        &format!(
            "{host}'s user accepted `Tag release`, which a program on this computer proposed."
        )
    ));

    // It runs, by its name or by the id the answer gave, its input held to
    // the type proposed.
    let (status, ran) =
        api.run(json!({ "command": "Tag release", "inputs": { "version": "2.4" } }));
    assert_eq!(status, 200, "{ran}");
    assert_eq!(ran["stdout"], "tagged v2.4\n");
    let (status, ran) = api.run(json!({ "command": made, "inputs": { "version": "2\n4" } }));
    assert_eq!(status, 400, "{ran}");
    let why = ran["error"].as_str().unwrap();
    assert!(why.starts_with("The value for INPUT_VERSION "), "{why}");
}

/// Release tags such as v2.4, a type the host's user made.
fn release_tag() -> CustomType {
    CustomType {
        id: Uuid::from_u128(77),
        name: "Release tag".into(),
        pattern: r"v\d+\.\d+".into(),
        ignore_case: false,
        several_lines: false,
        allow_empty: false,
        valid: vec!["v2.4".into()],
        invalid: vec!["2.4".into()],
    }
}

#[test]
fn an_accepted_change_runs_as_changed_and_keeps_who_may_run_it() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    pair.host.act(Action::SetInputTypes(vec![release_tag()]));
    let deploy = pair.offered(garden, "Deploy", "echo before");
    let host = pair.host.state().me.name.clone();
    let api = api(&pair.sandbox);

    let change = json!({"items": [{
        "project": "garden",
        "change": "deploy",
        "command": "echo \"deploying $INPUT_TAG\"",
        "inputs": {"TAG": "release tag"},
        "note": "Deploys the tag it is given, as the checklist asks.",
    }]});
    let (status, answer) = propose(&api, change);
    assert_eq!(status, 202, "{answer}");
    let id = answer["id"].as_str().unwrap().to_string();
    let item = &answer["items"][0];
    assert_eq!(
        (&item["kind"], &item["name"]),
        (&json!("change"), &json!("Deploy"))
    );
    assert_eq!(item["command_id"], json!(deploy), "the command it changes");

    // Until the user accepts, what runs is what they saved.
    let r = waiting(&pair.host);
    let (status, ran) = api.run(json!({ "command": "Deploy" }));
    assert_eq!((status, &ran["stdout"]), (200, &json!("before\n")), "{ran}");

    decide(&pair.host, &r, &[0], "Deployed with v2.4 first.");
    assert_eq!(
        named(&pair.host, garden, "Deploy"),
        Some(deploy),
        "the same command"
    );
    assert_eq!(runs_for(&pair.host, garden, deploy), vec![pair.sandbox_id]);
    let now = asked(&api, &id);
    assert_eq!(now["items"][0]["state"], "accepted", "{now}");
    assert_eq!(now["reply"], "Deployed with v2.4 first.");
    assert_eq!(
        now["stdout"],
        format!(
            "{host}'s user accepted `Deploy`. They replied: \"Deployed with v2.4 first.\" What \
             was accepted is in GET /v1/commands now, and runs like any other command."
        )
    );

    // The host holds the input to its own type.
    let (status, ran) = api.run(json!({ "command": "Deploy", "inputs": { "tag": "2.4" } }));
    assert_eq!(status, 400, "{ran}");
    let (status, ran) = api.run(json!({ "command": "Deploy", "inputs": { "tag": "v2.4" } }));
    assert_eq!(
        (status, &ran["stdout"]),
        (200, &json!("deploying v2.4\n")),
        "{ran}"
    );
}

#[test]
fn a_rejected_proposal_changes_nothing_and_the_reply_reaches_the_program() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let deploy = pair.offered(garden, "Deploy", "echo before");
    let host = pair.host.state().me.name.clone();
    let api = api(&pair.sandbox);
    let id = proposed(
        &api,
        json!({"items": [
            new_one("garden", "Lint"),
            {"project": "garden", "change": "Deploy", "command": "echo after", "note": "Shorter."},
        ]}),
    );
    let r = waiting(&pair.host);

    decide(&pair.host, &r, &[], " Use the staging\ntoken instead. ");
    let now = asked(&api, &id);
    assert_eq!(now["state"], "decided", "{now}");
    let states: Vec<_> = now["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| &i["state"])
        .collect();
    assert_eq!(states, [&json!("rejected"), &json!("rejected")]);
    assert_eq!(
        now["reply"], "Use the staging token instead.",
        "tidied to one line"
    );
    assert_eq!(
        now["stdout"],
        format!(
            "{host}'s user rejected `Lint` and `Deploy`. They replied: \"Use the staging token \
             instead.\""
        )
    );
    assert!(said(
        &pair.sandbox,
        &format!(
            "{host}'s user rejected `Lint` and `Deploy`, which a program on this computer \
             proposed. They replied: \u{201c}Use the staging token instead.\u{201d}"
        )
    ));
    assert_eq!(named(&pair.host, garden, "Lint"), None);
    let (status, ran) = api.run(json!({ "command": deploy }));
    assert_eq!((status, &ran["stdout"]), (200, &json!("before\n")), "{ran}");
    let (status, list) = api.json("/v1/proposals");
    assert_eq!(status, 200);
    assert_eq!(list["proposals"][0]["id"], id.as_str());
    assert_eq!(list["proposals"][0]["asked_now"], false);
}

#[test]
fn a_program_withdraws_what_still_waits_and_the_host_shows_it_no_more() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let host = pair.host.state().me.name.clone();
    let api = api(&pair.sandbox);
    let id = proposed(
        &api,
        json!({"items": [new_one("garden", "Lint"), new_one("garden", "Test")]}),
    );
    let r = waiting(&pair.host);
    // The user accepts one, and the other still waits.
    accept_only(&pair.host, &r, 0);
    assert_eq!(pair.host.state().proposals.len(), 1, "Test still waits");

    let (status, answer) = withdraw(&api, &id);
    assert_eq!(status, 200, "{answer}");
    let said_now = answer["stdout"].as_str().unwrap();
    assert!(
        said_now.starts_with(&format!(
            "Withdrew 1 item, which no longer shows on {host}. {host}'s user accepted `Lint`. \
             `Test` was withdrawn before {host}'s user decided."
        )),
        "{said_now}"
    );
    assert_eq!(answer["items"][1]["state"], "withdrawn");
    wait(&pair.host, "the sheet to have nothing to show", |s| {
        s.proposals.is_empty()
    });
    assert!(said(&pair.host, "took back what it proposed: `Test`."));
    assert!(
        named(&pair.host, garden, "Lint").is_some(),
        "what was decided stays"
    );
    assert_eq!(named(&pair.host, garden, "Test"), None);

    let (status, again) = withdraw(&api, &id);
    assert_eq!(status, 409, "{again}");
    let why = again["error"].as_str().unwrap();
    assert!(
        why.starts_with("Nothing was withdrawn: none of it was waiting."),
        "{why}"
    );
    let (status, _) = withdraw(&api, &Uuid::new_v4().to_string());
    assert_eq!(status, 404);
    // Nothing of it waits, so another may come.
    proposed(&api, json!({"items": [new_one("garden", "Test")]}));
}
