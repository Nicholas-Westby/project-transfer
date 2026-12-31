//! What a program can ask for besides a command's text: an approval for
//! each run, a rate limit, a hidden script, a group, and no runs of its
//! own. And what it reads before it proposes: how the other computer's
//! user likes commands to be made.

use crate::api_support::api;
use crate::core_support::wait;
use crate::proposal_support::*;
use crate::remote_support::*;
use project_transfer::core::Action;
use project_transfer::model::groups::Row;
use project_transfer::model::outline::full_name;
use project_transfer::proposals::{Decision, Revision, shown};
use project_transfer::remote_commands;
use serde_json::{Value, json};
use std::num::NonZeroU32;

fn asks() -> Value {
    json!({"items": [{
        "project": "garden",
        "name": "Tag release",
        "command": "echo tagged",
        "reason": "For the release script.",
        "require_approval": true,
        "rate_limit_seconds": 300,
        "hide_script": true,
        "group": "Build > Release",
    }]})
}

#[test]
fn a_command_is_made_with_the_options_it_was_proposed_with() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let api = api(&pair.sandbox);
    proposed(&api, asks());
    let r = waiting(&pair.host);
    decide(&pair.host, &r, &[0], "");
    let id = named(&pair.host, garden, "Tag release").expect("the command");
    let s = pair.host.state();
    let c = s.project(garden).unwrap().commands[0].clone();
    assert!(remote_commands::gated(&c) && c.hidden());
    assert_eq!(c.minimum_s, NonZeroU32::new(300));
    let order = &s.me.command_order[&garden];
    let at = order.groups.iter().position(|g| g.rows == [Row::Here(id)]);
    assert_eq!(full_name(&order.groups, at.unwrap()), "Build > Release");
    let name = pair.sandbox.state().me.name.clone();
    let told = format!("It runs on this computer when {name} asks and you approve.");
    drop(s);
    assert!(said(&pair.host, &told), "{:?}", pair.host.state().activity);

    // It really waits for the host's user, and its script stays there.
    let (_, listed) = api.json("/v1/commands");
    assert!(!listed.to_string().contains("echo tagged"), "{listed}");
    std::thread::scope(|scope| {
        let job = scope.spawn(|| api.run(json!({"command": "Tag release"})));
        wait(&pair.host, "a run to approve", |s| !s.approvals.is_empty());
        let ask = pair.host.state().approvals[0].clone();
        pair.host.act(Action::AnswerRun(ask.id, false));
        assert_ne!(job.join().unwrap().0, 200);
    });
}

/// The user revises what was proposed as they like: each option starts as
/// it was asked for.
#[test]
fn a_revision_starts_from_the_options_and_takes_back_any_of_them() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let api = api(&pair.sandbox);
    proposed(&api, asks());
    let r = waiting(&pair.host);
    let base = shown(&r, 0, &pair.host.state().projects, &[]).unwrap();
    let mut mine = Revision::new(&base, &r.items[0].options, false);
    assert!(mine.gated && mine.remote && mine.text.local.hidden);
    assert_eq!(mine.group, "Build > Release");
    mine.gated = false;
    mine.text.minimum_s = None;
    mine.text.local.hidden = false;
    mine.group.clear();
    let decision = Decision::Revise(Box::new(mine));
    send(&pair.host, &r, vec![(0, decision)], "");
    let s = pair.host.state();
    let c = &s.project(garden).unwrap().commands[0];
    assert!(!remote_commands::gated(c) && !c.hidden() && c.minimum_s.is_none());
    let order = s.me.command_order.get(&garden);
    assert!(order.is_none_or(|o| o.groups.is_empty()));
}

/// A command that the program may run only through its chain, which the
/// same proposal adds.
#[test]
fn a_command_without_runs_of_its_own_runs_as_a_step() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    project(&pair.host, dh.path(), "garden");
    let api = api(&pair.sandbox);
    let step = json!({
        "project": "garden", "name": "Stamp", "command": "echo stamped",
        "reason": "A step of the release.", "run_directly": false,
    });
    let chain = json!({
        "project": "garden", "name": "Release", "reason": "The whole release.",
        "chain": [{"run": "Stamp"}],
    });
    proposed(&api, json!({"items": [step, chain]}));
    let r = waiting(&pair.host);
    accept_only(&pair.host, &r, 0);
    let r = waiting(&pair.host);
    accept_only(&pair.host, &r, 1);
    let name = pair.sandbox.state().me.name.clone();
    let told = format!("{name} can run it only as a step of a chain.");
    assert!(said(&pair.host, &told), "{:?}", pair.host.state().activity);
    let (status, _) = api.run(json!({"command": "Stamp"}));
    assert_eq!(status, 404);
    let (status, ran) = api.run(json!({"command": "Release"}));
    assert_eq!(status, 200, "{ran}");
    assert!(ran["stdout"].as_str().unwrap().contains("stamped"), "{ran}");
}

/// The approval that its sheet showed is one for each run of the step.
#[test]
fn a_step_that_asks_for_approval_keeps_it_without_runs_of_its_own() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let mut step = new_one("garden", "Stamp");
    step["run_directly"] = json!(false);
    step["require_approval"] = json!(true);
    proposed(&api(&pair.sandbox), json!({"items": [step]}));
    let r = waiting(&pair.host);
    accept_only(&pair.host, &r, 0);
    let s = pair.host.state();
    let c = &s.project(garden).unwrap().commands[0];
    assert!(remote_commands::gated(c), "{:?}", c.remote);
    assert!(c.remote.as_ref().unwrap().computers.is_empty());
}

#[test]
fn what_an_option_cannot_be_is_said_by_its_name() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    pair.offered(garden, "Check", "echo checking");
    let api = api(&pair.sandbox);
    let change = |field: &str, value: Value| json!({"project": "garden", "change": "Check", "reason": "Better.", (field): value});
    let new = |field: &str, value: Value| {
        let mut item = new_one("garden", "Lint");
        item[field] = value;
        item
    };
    for (item, says) in [
        (change("require_approval", json!(false)), "require_approval"),
        (change("hide_script", json!(false)), "hide_script"),
        (change("run_directly", json!(true)), "run_directly"),
        (change("group", json!("Build")), "groups"),
        (new("rate_limit_seconds", json!(0)), "nonzero"),
        (new("requires_approval", json!(true)), "requires_approval"),
        (new("group", json!("Ungrouped")), "Ungrouped"),
    ] {
        let (status, answer) = propose(&api, json!({"items": [item.clone()]}));
        let why = answer["error"].as_str().unwrap_or_default();
        assert!(status == 400 && why.contains(says), "{item}: {answer}");
    }
    let (status, answer) = propose(
        &api,
        json!({"items": [change("require_approval", json!(true))]}),
    );
    assert_eq!(status, 202, "a change of an option alone: {answer}");
    let r = waiting(&pair.host);
    decide(&pair.host, &r, &[0], "");
    let s = pair.host.state();
    assert!(remote_commands::gated(
        &s.project(garden).unwrap().commands[0]
    ));
}

const LIKES: &str = "Name commands clearly.\nNo Python.";

#[test]
fn a_program_reads_how_the_user_likes_commands_before_and_after_it_proposes() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    project(&pair.host, dh.path(), "garden");
    let host = pair.host.state().me.name.clone();
    let api = api(&pair.sandbox);
    let (_, listed) = api.json("/v1/commands");
    assert!(listed.get("proposal_preferences").is_none(), "{listed}");

    pair.host.act(Action::SetProposalPreferences(LIKES.into()));
    let (_, listed) = api.json("/v1/commands");
    let said = &listed["proposal_preferences"][0];
    assert_eq!(
        (&said["computer"], &said["preferences"]),
        (&json!(host), &json!(LIKES))
    );
    let path = format!("/v1/groups?computer={}", host.replace(' ', "+"));
    assert_eq!(api.json(&path).1["proposal_preferences"], LIKES);
    let (status, answer) = propose(&api, json!({"items": [new_one("garden", "Lint")]}));
    assert_eq!(
        (status, &answer["proposal_preferences"]),
        (202, &json!(LIKES))
    );
    let stdout = answer["stdout"].as_str().unwrap();
    assert!(stdout.contains("`proposal_preferences`"), "{stdout}");

    // They are for proposals alone, so they go as those are turned off.
    pair.host.act(Action::SetTakeProposals(false));
    let (_, listed) = api.json("/v1/commands");
    assert!(listed.get("proposal_preferences").is_none(), "{listed}");
}
