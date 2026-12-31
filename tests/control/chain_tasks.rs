//! Chains with steps that the app does itself, over the control API: how a
//! program reads and proposes one, and that it runs once it is accepted.

use super::chains::untimed_all;
use crate::api_support::{Api, api};
use crate::core_support::ALL;
use crate::proposal_support::*;
use crate::pull_support::{garden, host_name, pull};
use crate::remote_support::*;
use project_transfer::chain::Task;
use project_transfer::core::Action;
use serde_json::{Value, json};

/// Why a chain of `project` with the one step `step` is refused.
fn refused(api: &Api, step: Value) -> String {
    let item = json!({"project": "garden", "name": "Send", "chain": [step], "reason": "Why not."});
    let (status, answer) = propose(api, json!({ "items": [item] }));
    assert_eq!(status, 400, "{answer}");
    // One that can't be read at all is told before any item is looked at.
    let why = answer["problems"][0]["problem"].as_str();
    let why = why.or(answer["error"].as_str());
    why.unwrap_or_else(|| panic!("{answer}")).to_string()
}

/// The steps of the first chain on the list.
fn listed(api: &Api) -> Value {
    let (_, list) = api.json("/v1/commands");
    let all = list["commands"].as_array().unwrap();
    let chain = all.iter().find(|c| c["chain"].is_array());
    chain.expect("a chain")["chain"].clone()
}

/// The program that asks for a build gets the files of it by itself, once
/// both users have said yes: one to the push, the other to the chain.
#[test]
fn a_program_proposes_a_chain_that_sends_its_computer_the_files() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (site, _) = garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    pull(&api);
    pair.sandbox.act(Action::SetAllows(pair.host_id, ALL));
    pair.sandbox.settle();
    command(&pair.host, site, "Build", "echo built > app.txt");
    let steps = json!([{"run": "Build"}, {"built_in": "push_files"}, {"built_in": "backup"}]);
    let item = json!({
        "project": "garden", "name": "Build and send", "chain": steps,
        "reason": "I try each build here.",
    });
    proposed(&api, json!({ "items": [item] }));
    let r = waiting(&pair.host);
    decide(&pair.host, &r, &[0], "");
    let chain = named(&pair.host, site, "Build and send").expect("the chain");
    {
        let s = pair.host.state();
        let all = &s.project(site).unwrap().commands;
        let steps = all.iter().find(|c| c.id == chain).unwrap();
        let steps = steps.chain.as_ref().unwrap();
        let built_in = steps.built_ins();
        assert_eq!(built_in[0].task, Task::PushFiles);
        assert_eq!(built_in[0].with.as_ref().unwrap().id, pair.sandbox_id);
        assert!(!built_in[0].over);
    }

    let (status, ran) = api.run(json!({"command": "Build and send"}));
    assert_eq!((status, &ran["exit_code"]), (200, &json!(0)), "{ran}");
    let (host, sandbox) = (host_name(&pair), pair.sandbox.state().me.name.clone());
    let said = untimed_all(&ran["stdout"]);
    assert!(
        said.contains(&format!("Pushed 1 file to {sandbox}")),
        "{said}"
    );
    assert!(said.contains(&format!(" on {host}.\n")), "{said}");
    assert!(ds.path().join("Dev/garden/app.txt").exists());

    // What it reads of a chain says whom a step is with, and is what it can
    // send back.
    let steps = listed(&api);
    assert_eq!(steps[1]["built_in"], "push_files", "{steps}");
    assert_eq!(steps[1]["computer"], json!(sandbox), "{steps}");
    assert!(steps[2].get("computer").is_none(), "{steps}");
    let mut again = json!([
        {"run": "Build"},
        {"built_in": "push_files", "computer": sandbox},
        {"built_in": "backup"},
    ]);
    let change = |steps: &Value| {
        json!({"items": [{
            "project": "garden", "change": "Build and send", "chain": steps,
            "reason": "My copy is only for tries.",
        }]})
    };
    let (status, answer) = propose(&api, change(&again));
    assert_eq!(status, 400, "{answer}");
    let why = answer["problems"][0]["problem"].as_str().unwrap();
    assert!(why.starts_with("It changes nothing"), "{why}");
    again[1]["replace_changes"] = json!(true);
    proposed(&api, change(&again));
    let r = waiting(&pair.host);
    decide(&pair.host, &r, &[0], "");
    let s = pair.host.state();
    let all = &s.project(site).unwrap().commands;
    let steps = all.iter().find(|c| c.id == chain).unwrap();
    assert!(steps.chain.as_ref().unwrap().built_ins()[0].over);
}

/// A step is with the computer that proposes it, or with none: another one's
/// name is told to nobody.
#[test]
fn what_no_step_can_be_is_refused_with_what_to_write() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    let host = host_name(&pair);
    let why = refused(&api, json!({"built_in": "restore"}));
    assert!(why.contains("push_files"), "{why}");
    let elsewhere = json!({"built_in": "push_files", "computer": "Elsewhere"});
    let why = refused(&api, elsewhere);
    assert_eq!(
        why,
        format!(
            "Step 1 is with a computer that {host} takes no proposal for. A built-in step is with \
             the computer that proposes it: leave out \"computer\"."
        )
    );
    let both = json!({"built_in": "push_files", "run": "Build"});
    let why = refused(&api, both);
    assert!(why.contains("tep 1 of the chain"), "{why}");
}
