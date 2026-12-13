//! What the host's user accepts is what showed, and nothing else: an
//! accept that no longer matches what is there now is refused, and an
//! input type goes in as Settings have it when the user accepts, or not at
//! all once it is gone. And Pull files, which gives the program a pull.
#![cfg(unix)]

mod api_support;
mod core_support;
mod proposal_support;
mod pull_support;
mod remote_support;

use api_support::api;
use project_transfer::command_text::CommandText;
use project_transfer::core::{Action, AppCore};
use project_transfer::input_types::{CustomType, InputType};
use project_transfer::model::ProjectId;
use project_transfer::proposals::{Decision, Received, State, shown};
use proposal_support::*;
use pull_support::{pull, pulled_to, read};
use remote_support::*;
use serde_json::json;
use uuid::Uuid;

/// Accepts item 0 of `r` with `hash` for what showed.
fn accept_as(core: &AppCore, r: &Received, hash: &str) {
    let shown = hash.to_string();
    send(core, r, vec![(0, Decision::Accept { shown })], "");
}

/// The one proposal waiting on `core`, and what its first item's problem is.
fn problem(core: &AppCore) -> Option<String> {
    let s = core.state();
    assert_eq!(s.proposals.len(), 1, "it still waits");
    assert_eq!(s.proposals[0].items[0].state, State::Waiting);
    s.proposals[0].items[0].problem.clone()
}

/// What the host's command `label` in `project` runs now.
fn line_of(core: &AppCore, project: ProjectId, label: &str) -> String {
    let s = core.state();
    let p = s.project(project).unwrap();
    let c = p.commands.iter().find(|c| !c.deleted && c.label == label);
    c.unwrap().line.clone()
}

#[test]
fn an_accept_that_no_longer_matches_what_showed_is_refused() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let deploy = pair.offered(garden, "Deploy", "echo before");
    let api = api(&pair.sandbox);
    let change = json!({"project": "garden", "change": "Deploy", "command": "echo after",
        "note": "New text."});
    proposed(&api, json!({ "items": [change] }));
    let r = waiting(&pair.host);
    let then = pair.host.state();
    let hash = shown(&r.items[0], &then.projects, &then.me.input_types)
        .unwrap()
        .hash;
    drop(then);

    // The host's user edits the command after the sheet drew it.
    let text = CommandText::new("Deploy", "echo before").described("Edited here.");
    pair.host.act(Action::EditCommand(garden, deploy, text));
    pair.host.settle();
    accept_as(&pair.host, &r, &hash);
    let why = problem(&pair.host).expect("a problem");
    assert!(why.starts_with("This changed since it showed."), "{why}");
    assert_eq!(line_of(&pair.host, garden, "Deploy"), "echo before");

    // Nor does a hash of nothing that showed take.
    for made_up in ["", "00"] {
        accept_as(&pair.host, &r, made_up);
        assert!(problem(&pair.host).is_some());
    }
    assert_eq!(line_of(&pair.host, garden, "Deploy"), "echo before");

    // As it shows now, it takes.
    decide(&pair.host, &r, &[0], "");
    assert_eq!(line_of(&pair.host, garden, "Deploy"), "echo after");
}

/// Release tags as the host's user has them: `pattern`, which `valid`
/// fits and `invalid` doesn't.
fn tag(pattern: &str, valid: &str, invalid: &str) -> CustomType {
    CustomType {
        id: Uuid::from_u128(77),
        name: "Release tag".into(),
        pattern: pattern.into(),
        ignore_case: false,
        several_lines: false,
        allow_empty: false,
        valid: vec![valid.into()],
        invalid: vec![invalid.into()],
    }
}

fn tagging() -> serde_json::Value {
    json!({"items": [{"project": "garden", "name": "Tag", "command": "echo \"tag $INPUT_TAG\"",
        "inputs": {"TAG": "Release tag"}, "note": "Tags."}]})
}

#[test]
fn an_input_type_goes_in_as_settings_have_it_when_the_user_accepts() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let set = |t: CustomType| {
        pair.host.act(Action::SetInputTypes(vec![t]));
        pair.host.settle();
    };
    set(tag(r"v\d+", "v2", "2"));
    let api = api(&pair.sandbox);
    proposed(&api, tagging());
    let r = waiting(&pair.host);
    let then = pair.host.state();
    let hash = shown(&r.items[0], &then.projects, &then.me.input_types)
        .unwrap()
        .hash;
    drop(then);

    // The host's user tightens the type before deciding: what showed
    // before is no longer what would be saved.
    set(tag(r"v\d+\.\d+", "v2.4", "v2"));
    accept_as(&pair.host, &r, &hash);
    let why = problem(&pair.host).expect("a problem");
    assert!(why.starts_with("This changed since it showed."), "{why}");

    decide(&pair.host, &r, &[0], "");
    let made = named(&pair.host, garden, "Tag").expect("the command");
    let s = pair.host.state();
    let c = s
        .project(garden)
        .unwrap()
        .commands
        .iter()
        .find(|c| c.id == made);
    let pattern = c.unwrap().input_types.iter().find_map(|t| match &t.kind {
        InputType::Custom(c) => Some(c.pattern.clone()),
        _ => None,
    });
    drop(s);
    assert_eq!(pattern.as_deref(), Some(r"v\d+\.\d+"));
    let (status, ran) = api.run(json!({ "command": "Tag", "inputs": { "tag": "v2" } }));
    assert_eq!(status, 400, "{ran}");
    let (status, ran) = api.run(json!({ "command": "Tag", "inputs": { "tag": "v2.4" } }));
    assert_eq!(
        (status, &ran["stdout"]),
        (200, &json!("tag v2.4\n")),
        "{ran}"
    );
}

#[test]
fn an_input_type_gone_from_settings_leaves_the_item_to_reject() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    pair.host
        .act(Action::SetInputTypes(vec![tag(r"v\d+", "v2", "2")]));
    pair.host.settle();
    let api = api(&pair.sandbox);
    let id = proposed(&api, tagging());
    let r = waiting(&pair.host);
    pair.host.act(Action::SetInputTypes(Vec::new()));
    pair.host.settle();

    decide(&pair.host, &r, &[0], "");
    let why = problem(&pair.host).expect("a problem");
    assert_eq!(
        why,
        "The input type `Release tag` is gone from Settings on this computer, so this can't \
         be accepted as it was proposed. Reject it."
    );
    assert_eq!(named(&pair.host, garden, "Tag"), None);
    decide(&pair.host, &r, &[], "Add the type back first.");
    assert!(pair.host.state().proposals.is_empty());
    assert_eq!(asked(&api, &id)["items"][0]["state"], "rejected");
}

#[test]
fn an_accepted_pull_files_lets_the_program_pull_that_project() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    std::fs::write(dh.path().join("src/garden/plan.txt"), "beds").unwrap();
    let api = api(&pair.sandbox);
    let ask = json!({"project": "garden", "pull_files": true, "note": "To read the plan."});
    let id = proposed(&api, json!({ "items": [ask] }));
    let r = waiting(&pair.host);
    let (status, _) = api.run(json!({ "command": "Pull files" }));
    assert_eq!(status, 404, "nothing to pull until the user accepts");

    decide(&pair.host, &r, &[0], "");
    let made = named(&pair.host, garden, "Pull files").expect("Pull files");
    assert_eq!(runs_for(&pair.host, garden, made), vec![pair.sandbox_id]);
    let now = asked(&api, &id);
    let item = &now["items"][0];
    assert_eq!(
        (&item["kind"], &item["state"]),
        (&json!("pull_files"), &json!("accepted"))
    );
    let answer = pull(&api);
    assert_eq!(read(pulled_to(&answer).join("plan.txt")), "beds");
}

#[test]
fn deletion_needs_consent_to_the_current_offered_command() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let deploy = pair.offered(garden, "Deploy", "echo before");
    let api = api(&pair.sandbox);
    let delete = json!({"project": "garden", "delete": "Deploy", "note": "Retired."});
    for bad in [
        json!({"items":[delete, delete]}),
        json!({"items":[{"project":"garden","delete":"Deploy"}]}),
        json!({"items":[{"project":"garden","delete":"Deploy","command":"oops","note":"Retired."}]}),
        json!({"items":[{"project":"garden","delete":"Unknown","note":"Retired."}]}),
        json!({"items":[delete,{"project":"garden","change":"Deploy","command":"new","note":"Changed."}]}),
    ] {
        let (status, body) = propose(&api, bad);
        assert_eq!(status, 400, "{body}");
    }
    let request = json!({"items":[delete]});
    let id = proposed(&api, request.clone());
    let r = waiting(&pair.host);
    decide(&pair.host, &r, &[], "");
    assert_eq!(asked(&api, &id)["items"][0]["state"], "rejected");
    assert_eq!(named(&pair.host, garden, "Deploy"), Some(deploy));
    let id = proposed(&api, request);
    let r = waiting(&pair.host);
    let then = pair.host.state();
    let hash = shown(&r.items[0], &then.projects, &[]).unwrap().hash;
    drop(then);
    pair.host.act(Action::EditCommand(
        garden,
        deploy,
        CommandText::new("Deploy", "echo edited"),
    ));
    pair.host.settle();
    accept_as(&pair.host, &r, &hash);
    assert!(problem(&pair.host).unwrap().contains("changed"));
    assert_eq!(line_of(&pair.host, garden, "Deploy"), "echo edited");
    decide(&pair.host, &r, &[0], "");
    let now = asked(&api, &id);
    assert_eq!(now["items"][0]["kind"], "delete");
    assert_eq!(now["items"][0]["command_id"], json!(deploy));
    assert_eq!(now["items"][0]["state"], "accepted");
    assert_eq!(named(&pair.host, garden, "Deploy"), None);
    let s = pair.host.state();
    let gone = s
        .project(garden)
        .unwrap()
        .commands
        .iter()
        .find(|c| c.id == deploy)
        .unwrap();
    assert!(gone.deleted && gone.remote.is_none() && gone.line.is_empty());
}

#[test]
fn a_push_grant_requires_the_hosts_approval_and_is_project_specific() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    project(&pair.sandbox, ds.path(), "garden");
    std::fs::write(ds.path().join("src/garden/report"), "report").unwrap();
    let api = api(&pair.sandbox);
    let ask = json!({"project":"garden", "push_files":true,"note":"Send a report."});
    for bad in [
        json!({"items":[ask,ask]}),
        json!({"items":[{"project":"garden","push_files":true,"pull_files":true}]}),
        json!({"items":[{"project":"garden","name":"push FILES","command":"echo spoof"}]}),
    ] {
        assert_eq!(propose(&api, bad).0, 400);
    }
    let id = proposed(&api, json!({"items":[ask]}));
    let r = waiting(&pair.host);
    let run = || api.run(json!({"command":"Push files"}));
    assert_eq!(run().0, 404);
    let mut changed = pair.host.state().projects.clone();
    changed[0].folders[0].local_path = None;
    let old = shown(&r.items[0], &changed, &[]).unwrap().hash;
    send(
        &pair.host,
        &r,
        vec![(0, Decision::Accept { shown: old })],
        "",
    );
    assert!(named(&pair.host, garden, "Push files").is_none());
    decide(&pair.host, &r, &[0], "");
    let made = named(&pair.host, garden, "Push files").unwrap();
    assert_eq!(runs_for(&pair.host, garden, made), vec![pair.sandbox_id]);
    assert_eq!(asked(&api, &id)["items"][0]["kind"], "push_files");
    let (status, answer) = run();
    assert_eq!(status, 200, "{answer}");
    assert_eq!(
        std::fs::read_to_string(dh.path().join("src/garden/report")).unwrap(),
        "report"
    );
}
