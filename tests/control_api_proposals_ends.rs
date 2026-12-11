//! How a proposal ends other than by a decision, and what the program is
//! told: the host's user unpairs the computer that made it, or turns
//! proposals off while it waits; and a decision that comes after it
//! ended saves nothing and says so. And a program that lost the answer to
//! its proposal still finds it by the id the next answer names, which
//! also says when to try again in a header.
#![cfg(unix)]

mod api_support;
mod core_support;
mod proposal_support;
mod remote_support;

use api_support::{Api, agent, api};
use core_support::{start_with_api, wait};
use project_transfer::core::Action;
use project_transfer::proposals::ended::How;
use proposal_support::*;
use remote_support::*;
use serde_json::{Value, json};

#[test]
fn unpairing_drops_what_waits_and_the_program_is_told_to_stop_asking() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    project(&pair.host, dh.path(), "garden");
    let host = pair.host.state().me.name.clone();
    let api = api(&pair.sandbox);
    let id = proposed(&api, json!({"items": [new_one("garden", "Lint")]}));
    waiting(&pair.host);
    let file = dh.path().join("home").join("proposals.json");
    assert!(std::fs::read_to_string(&file).unwrap().contains(&id));

    pair.host.act(Action::Unpair(pair.sandbox_id));
    pair.host.settle();
    assert!(pair.host.state().proposals.is_empty());
    let kept = std::fs::read_to_string(&file).unwrap_or_default();
    assert!(!kept.contains(&id), "{kept}");

    let now = asked(&api, &id);
    assert_eq!(now["state"], "gone", "{now}");
    assert_eq!(now.get("ask_again_seconds"), None, "nothing to wait for");
    assert_eq!(
        now["stdout"],
        format!(
            "{host} is no longer paired with this computer, so nothing of this proposal waits \
             there, and this computer stopped asking about it. Pair the two computers again \
             before proposing to it."
        )
    );
    assert!(said(
        &pair.sandbox,
        "is no longer paired with this computer"
    ));
    let (status, list) = api.json("/v1/proposals");
    assert_eq!(status, 200);
    assert_eq!(list["proposals"][0]["state"], "gone", "{list}");
}

#[test]
fn turning_proposals_off_turns_away_those_waiting_and_the_program_hears_so() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    project(&pair.host, dh.path(), "garden");
    let host = pair.host.state().me.name.clone();
    let api = api(&pair.sandbox);
    let id = proposed(&api, json!({"items": [new_one("garden", "Lint")]}));
    waiting(&pair.host);

    pair.host.act(Action::SetTakeProposals(false));
    pair.host.settle();
    assert!(pair.host.state().proposals.is_empty(), "nothing waits");
    assert!(said(&pair.host, "The proposal that waited was turned away"));
    let now = asked(&api, &id);
    assert_eq!(now["state"], "turned_away", "{now}");
    assert_eq!(now["items"][0]["state"], "turned_away");
    assert_eq!(
        now["stdout"],
        format!(
            "`Lint` was turned away: {host}'s user turned off \"Let paired computers propose \
             commands\" while it waited. Ask them to turn it on, then propose again."
        )
    );
    assert_eq!(withdraw(&api, &id).0, 409, "nothing of it waits");

    // Nothing of it holds the next one up once proposals are on again.
    pair.host.act(Action::SetTakeProposals(true));
    pair.host.settle();
    proposed(&api, json!({"items": [new_one("garden", "Lint")]}));
}

/// A decision that reaches a proposal after it ended another way saves
/// nothing, and says so: the program took it back, or the host's user
/// turned proposals off, as they accepted. One that reaches a proposal
/// they decided already is no news.
#[test]
fn a_decision_that_comes_too_late_saves_nothing_and_says_so() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let sandbox = pair.sandbox.state().me.name.clone();
    let api = api(&pair.sandbox);
    let late = |how: How| {
        let s = pair.host.state();
        let e = s.proposals_ended.last().cloned().unwrap();
        (e.how, e.too_late) == (how, true)
    };

    let id = proposed(&api, json!({"items": [new_one("garden", "Lint")]}));
    let r = waiting(&pair.host);
    assert_eq!(withdraw(&api, &id).0, 200);
    decide(&pair.host, &r, &[0], "Thanks.");
    assert!(said(
        &pair.host,
        &format!(
            "Nothing you decided was saved: {sandbox} took its proposal back before your \
             decision reached it."
        )
    ));
    assert!(late(How::Withdrawn));
    assert_eq!(named(&pair.host, garden, "Lint"), None);
    assert_eq!(asked(&api, &id)["state"], "withdrawn");

    proposed(&api, json!({"items": [new_one("garden", "Lint")]}));
    let r = waiting(&pair.host);
    pair.host.act(Action::SetTakeProposals(false));
    pair.host.settle();
    decide(&pair.host, &r, &[0], "");
    let off = "Nothing you decided was saved: proposals were turned off, which turned it \
               away before your decision reached it.";
    assert!(said(&pair.host, off), "{:#?}", pair.host.state().activity);
    assert!(late(How::TurnedAway));
    assert_eq!(named(&pair.host, garden, "Lint"), None);

    pair.host.act(Action::SetTakeProposals(true));
    pair.host.settle();
    proposed(&api, json!({"items": [new_one("garden", "Lint")]}));
    let r = waiting(&pair.host);
    decide(&pair.host, &r, &[0], "");
    let lines = pair.host.state().activity.len();
    decide(&pair.host, &r, &[0], "");
    assert_eq!(pair.host.state().activity.len(), lines, "said twice");
    let e = pair.host.state().proposals_ended.last().cloned().unwrap();
    assert_eq!((e.how, e.too_late), (How::Decided, false));
    assert!(named(&pair.host, garden, "Lint").is_some());
}

/// Proposes `body`: the status, the Retry-After header and the answer.
fn propose_with_header(api: &Api, body: Value) -> (u16, Option<String>, Value) {
    let mut answer = agent()
        .post(format!("{}/v1/proposals", api.url))
        .header("Authorization", format!("Bearer {}", api.token))
        .header("Content-Type", "application/json")
        .send(body.to_string())
        .unwrap();
    let after = answer.headers().get("retry-after");
    let after = after.map(|v| v.to_str().unwrap().to_string());
    let text = answer.body_mut().read_to_string().unwrap();
    (
        answer.status().as_u16(),
        after,
        serde_json::from_str(&text).unwrap(),
    )
}

/// The connection dropped after the host took the proposal in and before
/// the answer came, or this computer lost what it kept: the next proposal
/// is told which one waits, and that one can be asked about and withdrawn.
#[test]
fn a_program_that_lost_the_answer_finds_the_proposal_the_next_answer_names() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let Pair { host, sandbox, .. } = paired_with_api(dh.path(), ds.path());
    project(&host, dh.path(), "garden");
    let first = proposed(
        &api(&sandbox),
        json!({"items": [new_one("garden", "Lint")]}),
    );
    waiting(&host);
    let port = sandbox.port();
    drop(sandbox);
    freed(port);
    std::fs::remove_file(ds.path().join("home").join("proposals.json")).unwrap();
    let sandbox = start_with_api(ds.path());
    let api = api(&sandbox);
    let (status, _) = api.json(&format!("/v1/proposals/{first}"));
    assert_eq!(status, 404, "this computer knows it no more");

    let (status, after, answer) =
        propose_with_header(&api, json!({"items": [new_one("garden", "Test")]}));
    assert_eq!(status, 429, "{answer}");
    assert_eq!(answer["waiting_proposal"], first.as_str());
    assert_eq!(after.as_deref(), Some("30"), "as retry_after_seconds says");
    assert_eq!(answer["retry_after_seconds"], 30);
    let now = asked(&api, &first);
    assert_eq!(
        (&now["state"], &now["items"][0]["name"]),
        (&json!("waiting"), &json!("Lint")),
        "{now}"
    );
    let (status, gone) = withdraw(&api, &first);
    assert_eq!(status, 200, "{gone}");
    wait(&host, "nothing to wait", |s| s.proposals.is_empty());
    proposed(&api, json!({"items": [new_one("garden", "Test")]}));
}
