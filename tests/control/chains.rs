//! Chains through the control API: a program on the sandbox lists and runs
//! one that the host keeps, and proposes new ones and changes to them,
//! which the host's user accepts or rejects.

use crate::api_support::api;
use crate::chain_support::{again, chain, group, here, on, step, untimed};
use crate::core_support::wait;
use crate::proposal_support::*;
use crate::remote_support::*;
use crate::run_time::time_to_print;
use project_transfer::chain::{Until, When};
use project_transfer::core::{Action, AppCore};
use project_transfer::model::{Command, CommandId, ProjectId};
use serde_json::{Value, json};

fn command_of(core: &AppCore, project: ProjectId, id: CommandId) -> Command {
    let s = core.state();
    let p = s.project(project).unwrap();
    p.commands.iter().find(|c| c.id == id).unwrap().clone()
}

pub fn untimed_all(stdout: &Value) -> String {
    let lines = stdout.as_str().unwrap().lines();
    lines.map(|l| untimed(l) + "\n").collect()
}

#[test]
fn a_program_lists_a_chain_step_by_step_and_runs_it() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let tag = command(&pair.host, garden, "Tag", "echo \"tag $INPUT_TAG\"");
    let tell = here(
        "echo \"told of $INPUT_TAG\" >&2",
        "[Console]::Error.WriteLine(\"told of $INPUT_TAG\")",
    );
    let notify = command(&pair.host, garden, "Notify", tell);
    let twice = again(Until::Count, 2, 0, step(tag));
    let steps = chain([twice, group("Tell", [on(When::Always, step(notify))])]);
    let release = pair.offered_chain(garden, "Release", steps);
    let api = api(&pair.sandbox);

    let (status, list) = api.json("/v1/commands");
    assert_eq!(status, 200);
    assert_eq!(list["commands"].as_array().unwrap().len(), 1);
    let listed = &list["commands"][0];
    assert_eq!(
        (&listed["id"], &listed["name"], &listed["command"]),
        (&json!(release), &json!("Release"), &json!(""))
    );
    assert_eq!(
        listed["chain"],
        json!([
            {
                "step": "1",
                "run": "Tag",
                "command": "echo \"tag $INPUT_TAG\"",
                "description": "What Tag is for",
                "repeat": {"until": "count", "times": 2, "wait_seconds": 0},
            },
            {
                "step": "2",
                "group": "Tell",
                "if": "all_passed",
                "steps": [{
                    "step": "2.1",
                    "run": "Notify",
                    "command": tell,
                    "description": "What Notify is for",
                }],
            },
        ])
    );
    let names: Vec<&Value> = listed["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| &i["name"])
        .collect();
    assert_eq!(names, ["1.INPUT_TAG", "2.1.INPUT_TAG"]);

    let inputs = json!({"TAG": "v1", "2.1.INPUT_TAG": "v1 of garden"});
    let (status, ran) = api.run(json!({"command": "Release", "inputs": inputs}));
    assert_eq!(status, 200, "{ran}");
    assert_eq!(ran["exit_code"], 0);
    assert_eq!(
        untimed_all(&ran["stdout"]),
        "1 Tag · 1 of 2\ntag v1\nTag passed in <time>.\n\
         1 Tag · 2 of 2\ntag v1\nTag passed in <time>.\n\
         Group 2, Tell\n2.1 Notify\nNotify passed in <time>.\n"
    );
    assert_eq!(ran["stderr"], "told of v1 of garden\n");

    // A value missing for one step is said before anything runs.
    let (status, ran) = api.run(json!({"command": "Release", "inputs": {"1.TAG": "v1"}}));
    assert_eq!(status, 400);
    assert_eq!(
        ran["error"],
        "`Release` needs a value for 2.1.INPUT_TAG. Give it under \"inputs\", or \"\" to leave it \
         empty."
    );
    // Its commands still don't run by themselves.
    assert_eq!(
        api.run(json!({"command": "Notify", "inputs": {"TAG": "x"}}))
            .0,
        404
    );
}

/// The chain and a command it needs, in one proposal: its user accepts the
/// command first, and the chain then runs for the proposing computer
/// alone, as a new command does.
#[test]
fn a_program_proposes_a_chain_with_a_new_command_in_it() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let deploy = command(&pair.host, garden, "Deploy", "echo deployed");
    let host = pair.host.state().me.name.clone();
    let api = api(&pair.sandbox);
    let items = json!([
        {"project": "garden", "name": "Is it up", "command": "echo up", "reason": "Looks."},
        {
            "project": "garden",
            "name": "Ship",
            "description": "Deploys, then looks whether it is up.",
            "chain": [
                {"run": "Deploy"},
                {"group": "Wait", "repeat": {"until": "passes", "times": 3}, "steps": [
                    {"run": "Is it up", "repeat": {"until": "passes", "times": 5, "wait_seconds": 1}},
                ]},
            ],
            "reason": "One run in place of two.",
        },
    ]);
    let (status, answer) = propose(&api, json!({ "items": items }));
    assert_eq!(status, 202, "{answer}");
    let id = answer["id"].as_str().unwrap().to_string();
    let kinds = [&answer["items"][0]["kind"], &answer["items"][1]["kind"]];
    assert_eq!(kinds, ["new", "new_chain"]);
    assert!(said(
        &pair.sandbox,
        "proposed 1 new command and 1 new chain to"
    ));

    // The chain alone can't be accepted: what it runs isn't there.
    let r = waiting(&pair.host);
    accept_only(&pair.host, &r, 1);
    assert_eq!(named(&pair.host, garden, "Ship"), None);
    let item = waiting(&pair.host).items[1].clone();
    assert_eq!(
        item.problem.as_deref(),
        Some("This chain runs `Is it up`. Accept that one first, or accept all together.")
    );

    decide(&pair.host, &r, &[0, 1], "");
    let ship = named(&pair.host, garden, "Ship").expect("the chain");
    assert_eq!(runs_for(&pair.host, garden, ship), vec![pair.sandbox_id]);
    // What else it runs still isn't the sandbox's to run by itself.
    assert!(runs_for(&pair.host, garden, deploy).is_empty());
    let now = asked(&api, &id);
    assert_eq!(now["items"][1]["command_id"], json!(ship));
    assert_eq!(
        now["stdout"],
        format!(
            "{host}'s user accepted `Is it up` and `Ship`. Check GET /v1/commands?command=<its name> for current access and revisions."
        )
    );

    let (status, ran) = api.run(json!({"command": "Ship"}));
    assert_eq!(status, 200, "{ran}");
    assert_eq!(ran["exit_code"], 0);
    let stdout = untimed_all(&ran["stdout"]);
    for said in [
        "deployed\nDeploy passed in <time>.\n",
        "2.1 Is it up · try 1 of at most 5\nup\nIs it up passed in <time>.\n",
    ] {
        assert!(stdout.contains(said), "{stdout}");
    }
}

#[test]
fn a_program_changes_and_deletes_a_chain_once_its_user_accepts() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let build = command(&pair.host, garden, "Build", "echo built");
    command(&pair.host, garden, "Test", "echo tested; exit 2");
    let both = pair.offered_chain(garden, "Both", chain([step(build)]));
    let api = api(&pair.sandbox);
    let change = json!({"project": "garden", "change": "Both", "name": "Check",
        "chain": [{"run": "Build"}, {"run": "Test"}], "reason": "Runs the tests too."});

    // Rejected, it stays as it was.
    let id = proposed(&api, json!({ "items": [change] }));
    let r = waiting(&pair.host);
    decide(&pair.host, &r, &[], "Not yet.");
    let now = asked(&api, &id);
    assert_eq!(now["items"][0]["state"], "rejected");
    assert_eq!(now["items"][0]["kind"], "change_chain");
    let before = command_of(&pair.host, garden, both);
    assert_eq!(
        (before.label.as_str(), before.chain.unwrap().len_steps()),
        ("Both", 1)
    );

    proposed(&api, json!({ "items": [change] }));
    let r = waiting(&pair.host);
    decide(&pair.host, &r, &[0], "");
    let after = command_of(&pair.host, garden, both);
    assert_eq!(
        (after.label.as_str(), after.chain.unwrap().len_steps()),
        ("Check", 2)
    );
    let (status, ran) = api.run(json!({"command": "Check"}));
    assert_eq!((status, &ran["exit_code"]), (200, &json!(2)), "{ran}");

    // A text is no change to a chain, nor steps one to a command.
    let slips = [
        json!({"project": "garden", "change": "Check", "command": "make", "reason": "n"}),
        json!({"project": "garden", "change": "Check", "chain": [{"run": "Check"}], "reason": "n"}),
        json!({"project": "garden", "name": "Nightly", "chain": [{"run": "Lint"}], "reason": "n"}),
    ];
    let wants = [
        "is a chain on",
        "which is a chain or a built-in command",
        "has no command named `Lint`, which step 1 names. It runs none there for this computer.",
    ];
    for (slip, want) in slips.into_iter().zip(wants) {
        let (status, answer) = propose(&api, json!({ "items": [slip] }));
        let error = answer["error"].as_str().unwrap();
        assert_eq!(status, 400, "{answer}");
        assert!(error.contains(want), "{error}");
        assert_eq!(answer["problems"][0]["item"], 0);
    }

    proposed(
        &api,
        json!({"items": [{"project": "garden", "delete": "Check", "reason": "Unused."}]}),
    );
    let r = waiting(&pair.host);
    decide(&pair.host, &r, &[0], "");
    assert_eq!(named(&pair.host, garden, "Check"), None);
    // What it ran stays.
    assert!(named(&pair.host, garden, "Build").is_some());
}

/// What its user looked over is what is saved. A command the chain runs
/// that changed since the sheet drew it sends the chain back to them.
#[test]
fn a_proposed_chain_whose_command_changed_waits_to_be_looked_over_again() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let build = command(&pair.host, garden, "Build", "echo built");
    let api = api(&pair.sandbox);
    let chain = json!({"project": "garden", "name": "Nightly", "chain": [{"run": "Build"}]});
    proposed(&api, json!({ "items": [chain] }));
    let r = waiting(&pair.host);
    let hash = {
        let s = pair.host.state();
        let shown = project_transfer::proposals::shown(&r, 0, &s.projects, &[]);
        shown.unwrap().hash
    };
    let text = project_transfer::command_text::CommandText::new("Build", "echo other");
    pair.host.act(Action::EditCommand(garden, build, text));
    let accept = project_transfer::proposals::Decision::Accept { shown: hash };
    send(&pair.host, &r, vec![(0, accept)], "");
    assert_eq!(named(&pair.host, garden, "Nightly"), None);
    let r = waiting(&pair.host);
    assert_eq!(
        r.items[0].problem.as_deref(),
        Some("This changed since it showed. Look it over again.")
    );
    decide(&pair.host, &r, &[0], "");
    let (status, ran) = api.run(json!({"command": "Nightly"}));
    assert_eq!(status, 200, "{ran}");
    assert!(
        ran["stdout"].as_str().unwrap().contains("\nother\n"),
        "{ran}"
    );
}

/// The time runs for the whole chain, and when it is out, so is the chain.
#[test]
fn a_chain_that_outlasts_its_time_is_stopped_with_the_steps_left() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let check = command(&pair.host, garden, "Check", "echo checked; exit 1");
    let forever = again(Until::Passes, 1_000, 3_600, step(check));
    let poll = pair.offered_chain(garden, "Poll", chain([forever]));
    let api = api(&pair.sandbox);
    let limit = time_to_print(&pair, &api, garden);
    let (status, ran) = api.run(json!({"command": "Poll", "timeout_seconds": limit}));
    assert_eq!(status, 200, "{ran}");
    assert_eq!(
        (&ran["timed_out"], &ran["exit_code"]),
        (&json!(true), &json!(null))
    );
    assert!(
        ran["stdout"].as_str().unwrap().contains("checked\n"),
        "{ran}"
    );
    wait(&pair.host, "the chain to stop on the host", |s| {
        s.command_runs[&poll].status == project_transfer::core::RunStatus::Exited(None)
    });
}
