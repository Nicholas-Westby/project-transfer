//! What the host turns a proposal away for, and what the program is told:
//! the limits on how many come, its user's setting, and items that can't
//! be shown. A proposal that waits also waits through a restart.

use crate::api_support::api;
use crate::core_support::start;
use crate::proposal_support::*;
use crate::remote_support::*;
use project_transfer::core::Action;
use serde_json::{Value, json};

#[test]
fn one_proposal_waits_at_a_time_and_at_most_ten_come_in_an_hour() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    project(&pair.host, dh.path(), "garden");
    let host = pair.host.state().me.name.clone();
    let api = api(&pair.sandbox);

    let first = proposed(&api, json!({"items": [new_one("garden", "Lint")]}));
    let (status, answer) = propose(&api, json!({"items": [new_one("garden", "Test")]}));
    assert_eq!(status, 429, "{answer}");
    assert_eq!(answer["waiting_proposal"], first.as_str());
    assert_eq!(answer["retry_after_seconds"], 30);
    let why = answer["error"].as_str().unwrap();
    assert!(
        why.starts_with(&format!(
            "A proposal from this computer, {first}, still waits for {host}'s user"
        )),
        "{why}"
    );
    assert_eq!(
        pair.host.state().proposals.len(),
        1,
        "the second never shows"
    );

    // Withdrawn, the next may come, until ten came in the hour.
    assert_eq!(withdraw(&api, &first).0, 200);
    for n in 2..=10 {
        let id = proposed(
            &api,
            json!({"items": [new_one("garden", &format!("Lint {n}"))]}),
        );
        assert_eq!(withdraw(&api, &id).0, 200);
    }
    let (status, answer) = propose(&api, json!({"items": [new_one("garden", "Test")]}));
    assert_eq!(status, 429, "{answer}");
    assert_eq!(answer["waiting_proposal"], Value::Null);
    let after = answer["retry_after_seconds"].as_u64().unwrap();
    assert!((3500..=3600).contains(&after), "{answer}");
    let why = answer["error"].as_str().unwrap();
    assert!(why.contains("10 proposals"), "{why}");
    assert!(pair.host.state().proposals.is_empty());
}

#[test]
fn a_proposal_holds_one_to_ten_items() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    project(&pair.host, dh.path(), "garden");
    let api = api(&pair.sandbox);
    let items = |n: usize| -> Vec<Value> {
        (1..=n)
            .map(|i| new_one("garden", &format!("Step {i}")))
            .collect()
    };

    let (status, answer) = propose(&api, json!({ "items": items(11) }));
    assert_eq!(status, 400, "{answer}");
    assert_eq!(
        answer["error"],
        "The proposal has 11 items, and one holds at most 10. Propose the rest in another once \
         this one is decided. GET /v1/help?topic=propose shows a proposal."
    );
    let (status, answer) = propose(&api, json!({ "items": [] }));
    assert_eq!(status, 400, "{answer}");
    assert!(pair.host.state().proposals.is_empty());

    proposed(&api, json!({ "items": items(10) }));
    assert_eq!(waiting(&pair.host).items.len(), 10);
}

#[test]
fn while_its_user_takes_no_proposals_the_program_is_told_why() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    project(&pair.host, dh.path(), "garden");
    let host = pair.host.state().me.name.clone();
    let api = api(&pair.sandbox);
    pair.host.act(Action::SetTakeProposals(false));
    pair.host.settle();

    let (status, answer) = propose(&api, json!({"items": [new_one("garden", "Lint")]}));
    assert_eq!(status, 403, "{answer}");
    assert_eq!(
        answer["error"],
        format!(
            "{host}'s user doesn't take proposed commands: \"Let paired computers propose \
             commands\" is off in Project Transfer's Settings there. Ask them to turn it on, \
             then propose again."
        )
    );
    assert!(pair.host.state().proposals.is_empty());

    pair.host.act(Action::SetTakeProposals(true));
    pair.host.settle();
    proposed(&api, json!({"items": [new_one("garden", "Lint")]}));
    waiting(&pair.host);
}

#[test]
fn a_proposal_waits_through_a_restart_and_is_decided_after() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let Pair {
        host,
        sandbox,
        host_id,
        sandbox_id,
    } = paired_with_api(dh.path(), ds.path());
    let garden = project(&host, dh.path(), "garden");
    let api = api(&sandbox);
    let id = proposed(&api, json!({"items": [new_one("garden", "Lint")]}));
    let before = waiting(&host);

    let port = host.port();
    drop(host);
    freed(port);
    let host = start(dh.path());
    assert_eq!((host.state().me.id, host.port()), (host_id, port));
    let r = waiting(&host);
    assert_eq!((r.id, &r.items), (before.id, &before.items));
    assert_eq!(host.sounds_played(), 0, "one kept from before is no news");
    let now = asked(&api, &id);
    assert_eq!(
        (&now["state"], &now["asked_now"]),
        (&json!("waiting"), &json!(true))
    );

    // Still one at a time.
    let (status, _) = propose(&api, json!({"items": [new_one("garden", "Test")]}));
    assert_eq!(status, 429);

    decide(&host, &r, &[0], "");
    let made = named(&host, garden, "Lint").expect("the command");
    assert_eq!(runs_for(&host, garden, made), vec![sandbox_id]);
    let now = asked(&api, &id);
    assert_eq!(now["items"][0]["command_id"], json!(made), "{now}");
}

#[test]
fn items_that_cant_be_shown_are_turned_away_with_what_to_fix() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    pair.offered(garden, "Deploy", "echo deploy");
    command(&pair.host, garden, "Secret", "echo secret");
    let host = pair.host.state().me.name.clone();
    let api = api(&pair.sandbox);
    let change = |of: &str, why: &str| json!({"project": "garden", "change": of, "command": "echo changed", "reason": why});
    let bell = json!({"project": "garden", "name": "Tag\u{7}release", "command": "echo"});
    let typed = json!({"project": "garden", "name": "Tag", "command": "echo \"$INPUT_TAG\"",
        "inputs": {"TAG": "Release tag"}});
    let cases: Vec<(Value, u16, String)> = vec![
        (
            json!({"items": [bell]}),
            400,
            "items[0]: The name has a character that doesn't show, U+0007.".into(),
        ),
        (
            json!({"items": [change("Deploy", "")]}),
            400,
            "items[0]: Its user reads why you propose this before they decide.".into(),
        ),
        (
            json!({"items": [{"project": "garden", "nmae": "Lint"}]}),
            400,
            "unknown field `nmae`".into(),
        ),
        (
            json!({"computer": "Nobody", "items": [new_one("garden", "Lint")]}),
            404,
            "isn't paired with a computer named `Nobody`".into(),
        ),
        (
            json!({"items": [new_one("orchard", "Lint")]}),
            400,
            format!(
                "items[0] (`Lint`): {host} has no project named `orchard`. Its projects: `garden`."
            ),
        ),
        (
            json!({"items": [change("Secret", "Says more.")]}),
            400,
            format!(
                "items[0] (`Secret`): {host} doesn't run a command named `Secret` in `garden` for this computer"
            ),
        ),
        // Nothing that shows nothing, in a name or a reason.
        (
            json!({"items": [{"project": "garden", "name": "Li\u{200D}nt", "command": "make lint"}]}),
            400,
            "items[0]: The name has a character that doesn't show, U+200D.".into(),
        ),
        (
            json!({"items": [change("Deploy", "Shorter.\u{202E}")]}),
            400,
            "items[0]: The reason has a character that doesn't show, U+202E.".into(),
        ),
        // What only the host can tell, it says: a name like one there.
        (
            json!({"items": [new_one("garden", "secret")]}),
            400,
            format!(
                "items[0] (`secret`): `garden` on {host} has a command named `Secret` already, \
                 which reads like `secret`. Choose another name."
            ),
        ),
        (
            json!({"items": [new_one("garden", "D\u{0435}ploy")]}),
            400,
            format!(
                "items[0] (`D\u{0435}ploy`): `garden` on {host} has a command named `Deploy` \
                 already, which reads like `D\u{0435}ploy`. Choose another name, or propose a \
                 change to that command."
            ),
        ),
        (
            json!({"items": [new_one("garden", "Lint"), typed]}),
            400,
            format!(
                "items[1] (`Tag`): {host} has no type of input called `Release tag`, which INPUT_TAG is given."
            ),
        ),
    ];
    for (body, status, part) in cases {
        let (got, answer) = propose(&api, body.clone());
        assert_eq!(got, status, "{body}: {answer}");
        let why = answer["error"].as_str().unwrap();
        assert!(why.contains(&part), "{body}:\n{why}\nhas no\n{part}");
    }
    assert!(pair.host.state().proposals.is_empty(), "none of it shows");
    let (_, list) = api.json("/v1/proposals");
    assert_eq!(list["proposals"], json!([]), "nor is any kept here");
}
