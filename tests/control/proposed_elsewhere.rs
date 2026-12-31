//! A proposed chain with commands of other projects: which of them a
//! program can name, that it runs them once the user accepts, and what a
//! refusal tells it of the rest.

use super::chains::untimed_all;
use crate::api_support::{Api, api};
use crate::proposal_support::*;
use crate::pull_support::{garden, host_name, pull};
use crate::remote_support::*;
use project_transfer::proposals::shown;
use serde_json::{Value, json};

/// `chain` as the new chain `name` of `project`.
fn new_chain(project: &str, name: &str, chain: Value) -> Value {
    json!({"project": project, "name": name, "chain": chain, "reason": "One run for all of it."})
}

/// Why a chain of `project` with the one step `step` is refused.
fn refused(api: &Api, project: &str, step: Value) -> String {
    let item = new_chain(project, "Tidy", json!([step]));
    let (status, answer) = propose(api, json!({ "items": [item] }));
    assert_eq!(status, 400, "{answer}");
    answer["problems"][0]["problem"]
        .as_str()
        .unwrap()
        .to_string()
}

/// What a refusal says of a step of another project, whatever is wrong
/// with it.
fn nowhere(host: &str) -> String {
    format!("Step 1 names no command of another project that {host} tells this computer of.")
}

/// The steps of the first chain on the list, as a program sends them back.
fn steps_listed(api: &Api) -> Value {
    fn stripped(steps: &Value) -> Value {
        let strip = |step: &Value| {
            let mut step = step.as_object().unwrap().clone();
            for shown in ["step", "command", "description"] {
                step.remove(shown);
            }
            if let Some(steps) = step.get("steps").map(stripped) {
                step.insert("steps".into(), steps);
            }
            Value::Object(step)
        };
        steps.as_array().unwrap().iter().map(strip).collect()
    }
    let (_, list) = api.json("/v1/commands");
    let all = list["commands"].as_array().unwrap();
    let chain = all.iter().find(|c| c["chain"].is_array());
    stripped(&chain.expect("a chain")["chain"])
}

/// Of a project that only the other computer has, what runs there for this
/// one can be a step, and nothing else is heard of.
#[test]
fn a_program_proposes_a_chain_that_runs_in_another_project() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let site = project(&pair.host, dh.path(), "site");
    let tools = project(&pair.host, dh.path(), "tools");
    command(&pair.host, site, "Build", "echo built");
    pair.offered(tools, "Format", "echo formatted > here");
    let publish = command(&pair.host, tools, "Publish", "echo hunter2");
    let api = api(&pair.sandbox);
    let host = host_name(&pair);
    for (project, name) in [
        ("tools", "Publish"),
        ("tools", &publish.to_string()),
        ("tools", "Nothing"),
        ("payroll", "Format"),
    ] {
        let why = refused(&api, "site", json!({"run": name, "project": project}));
        assert!(why.starts_with(&nowhere(&host)), "{name}: {why}");
        assert_eq!(
            why,
            refused(&api, "site", json!({"run": "x", "project": "y"}))
        );
    }

    let tidy = json!({"group": "Tidy", "steps": [{"run": "format", "project": "Tools"}]});
    let steps = json!([{"run": "Build", "project": "site"}, tidy]);
    proposed(
        &api,
        json!({"items": [new_chain("site", "Release", steps)]}),
    );
    let r = waiting(&pair.host);
    {
        let s = pair.host.state();
        let chain = shown(&r, 0, &s.projects, &[]).unwrap().chain.unwrap();
        let steps = chain.after.numbered().into_iter();
        let steps: Vec<_> = steps
            .map(|(n, s)| (n, s.command.title(), s.command.folder.is_some()))
            .collect();
        assert_eq!(
            steps,
            [
                ("1".into(), "Build".into(), false),
                ("2.1".into(), "Format · tools".into(), true),
            ]
        );
    }
    decide(&pair.host, &r, &[0], "");
    let release = named(&pair.host, site, "Release").expect("the chain");
    assert_eq!(runs_for(&pair.host, site, release), [pair.sandbox_id]);
    let (status, ran) = api.run(json!({"command": "Release"}));
    assert_eq!((status, &ran["exit_code"]), (200, &json!(0)), "{ran}");
    assert_eq!(
        untimed_all(&ran["stdout"]),
        "1 Build\nbuilt\nBuild passed in <time>.\nGroup 2, Tidy\n2.1 Format · tools\nFormat \
         passed in <time>.\n"
    );
    assert!(dh.path().join("src/tools/here").exists());

    // What it reads of a chain is what it can send.
    let listed = steps_listed(&api);
    assert_eq!(listed[1]["steps"][0]["project"], "tools");
    let change = |steps: Value| json!({"items": [{"project": "site", "change": "Release", "chain": steps, "reason": "n"}]});
    let (status, answer) = propose(&api, change(listed.clone()));
    let same = "It changes nothing: `Release` is like that already.";
    assert_eq!(
        (status, &answer["problems"][0]["problem"]),
        (400, &json!(same)),
        "{answer}"
    );
    let mut twice = listed;
    twice[1]["steps"][0]["repeat"] = json!({"until": "count", "times": 2});
    proposed(&api, change(twice));
    decide(&pair.host, &waiting(&pair.host), &[0], "");
    let (_, ran) = api.run(json!({"command": "Release"}));
    let out = untimed_all(&ran["stdout"]);
    assert!(out.contains("2.1 Format · tools · 2 of 2"), "{out}");
}

/// The list of that project's rows names them all, so a step can too. The
/// other computer goes by signs that this one has the project, which go
/// along only for one that a step names.
#[test]
fn of_a_project_on_both_computers_any_command_can_be_a_step() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (garden, folder) = garden(&pair, dh.path());
    command(&pair.host, garden, "Deploy", "echo deployed > there");
    let site = project(&pair.host, dh.path(), "site");
    let api = api(&pair.sandbox);
    let host = host_name(&pair);
    let step = || json!({"run": "Deploy", "project": "garden"});
    let why = refused(&api, "site", step());
    assert!(why.starts_with(&nowhere(&host)), "{why}");

    pull(&api);
    // Its own rows are no steps, as the list doesn't tell them apart.
    let why = refused(
        &api,
        "site",
        json!({"run": "Pull files", "project": "garden"}),
    );
    assert!(why.starts_with(&nowhere(&host)), "{why}");
    let item = new_chain("site", "Release", json!([step()]));
    proposed(&api, json!({ "items": [item] }));
    decide(&pair.host, &waiting(&pair.host), &[0], "");
    assert!(named(&pair.host, site, "Release").is_some());
    let (status, ran) = api.run(json!({"command": "Release"}));
    assert_eq!((status, &ran["exit_code"]), (200, &json!(0)), "{ran}");
    assert!(folder.join("there").exists());
    // It runs in the chain alone.
    assert_eq!(api.run(json!({"command": "Deploy"})).0, 404);
}

/// Accept all takes a new command and the chain that runs it as they
/// showed, also where the command is to run in the chain alone.
#[test]
fn a_chain_and_a_new_command_of_another_project_are_accepted_at_once() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let site = project(&pair.host, dh.path(), "site");
    let tools = project(&pair.host, dh.path(), "tools");
    let api = api(&pair.sandbox);
    let lint = json!({
        "project": "tools",
        "name": "Lint",
        "command": "echo linted > here",
        "reason": "For the chain.",
        "run_directly": false,
        "rate_limit_seconds": 60,
    });
    let steps = json!([{"run": "Lint", "project": "tools"}]);
    let release = new_chain("site", "Release", steps);
    proposed(&api, json!({"items": [lint, release]}));
    let r = waiting(&pair.host);
    decide(&pair.host, &r, &[0, 1], "");
    assert_eq!(pair.host.state().proposals, []);
    let lint = named(&pair.host, tools, "Lint").expect("the command");
    assert!(runs_for(&pair.host, tools, lint).is_empty());
    assert!(named(&pair.host, site, "Release").is_some());
    let (status, ran) = api.run(json!({"command": "Release"}));
    assert_eq!((status, &ran["exit_code"]), (200, &json!(0)), "{ran}");
    assert!(dh.path().join("src/tools/here").exists());
}
