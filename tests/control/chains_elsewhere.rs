//! A chain with a command of another project, through the control API: how
//! a program reads it, runs it and can't propose it.

use super::chains::untimed_all;
use crate::api_support::api;
use crate::chain_support::{chain, step};
use crate::proposal_support::*;
use crate::remote_support::*;
use project_transfer::chain::CommandRef;
use serde_json::json;

/// A step of another project says whose it is, in a field of its own, and
/// runs there. What a program proposes names its own project's commands.
#[test]
fn a_program_reads_which_project_a_step_is_of() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let tools = project(&pair.host, dh.path(), "tools");
    let build = command(&pair.host, garden, "Build", "echo built");
    let format = command(&pair.host, tools, "Format", "echo formatted > here");
    let there = CommandRef::new(tools, format, garden);
    pair.offered_chain(garden, "Release", chain([step(build), step(there)]));
    let api = api(&pair.sandbox);
    let (_, list) = api.json("/v1/commands");
    assert_eq!(
        list["commands"][0]["chain"],
        json!([
            {
                "step": "1",
                "run": "Build",
                "command": "echo built",
                "description": "What Build is for",
            },
            {
                "step": "2",
                "if": "all_passed",
                "run": "Format",
                "project": "tools",
                "command": "echo formatted > here",
                "description": "What Format is for",
            },
        ])
    );
    let (status, ran) = api.run(json!({"command": "Release"}));
    assert_eq!((status, &ran["exit_code"]), (200, &json!(0)), "{ran}");
    assert_eq!(
        untimed_all(&ran["stdout"]),
        "1 Build\nbuilt\nBuild passed in <time>.\n2 Format · tools\nFormat passed in <time>.\n"
    );
    let steps = [&ran["steps"][0], &ran["steps"][1]];
    assert_eq!(steps.map(|s| &s["run"]), ["Build", "Format"]);
    assert_eq!(
        steps.map(|s| &s["project"]),
        [&json!(null), &json!("tools")]
    );
    assert!(dh.path().join("src/tools/here").exists());

    let step = json!({"run": "Format", "project": "tools"});
    let item = json!({"project": "garden", "name": "Tidy", "chain": [step], "note": "n"});
    let (status, answer) = propose(&api, json!({ "items": [item] }));
    assert_eq!(status, 400, "{answer}");
    let error = answer["error"].as_str().unwrap();
    assert!(
        error.contains("A proposed chain runs commands of its own project alone"),
        "{error}"
    );
}
