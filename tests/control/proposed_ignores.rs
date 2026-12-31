//! Ignore rules that a program proposes for a project of a paired
//! computer: what it reads of the ones there, and what accepting changes.

use crate::api_support::{Api, api};
use crate::proposal_support::*;
use crate::pull_support::{garden, pull};
use crate::remote_support::*;
use project_transfer::core::Action;
use project_transfer::ignore_rules::{Conditional, ProjectIgnores};
use project_transfer::model::ProjectId;
use project_transfer::proposals::{Decision, ignores::review};
use serde_json::{Value, json};
use std::path::Path;

/// Garden on both computers, where the host leaves `tmp/` out of its
/// transfers.
fn both(dh: &Path, ds: &Path) -> (Pair, Api, ProjectId) {
    let pair = paired_with_api(dh, ds);
    let (garden, _) = garden(&pair, dh);
    let api = api(&pair.sandbox);
    let (_, told) = api.json("/v1/ignores");
    assert_eq!(told["projects"], json!([]), "none that both have yet");
    assert!(
        told["all_projects"].is_null(),
        "so it told no rules: {told}"
    );
    pull(&api);
    let own = ProjectIgnores {
        patterns: vec!["tmp/".into()],
        conditional: Vec::new(),
    };
    pair.host.act(Action::SetProjectIgnores(garden, own));
    (pair, api, garden)
}

fn asks() -> Value {
    json!({"items": [{
        "project": "garden",
        "reason": "Coverage reports are made anew on each computer.",
        "ignores": {
            "add": ["coverage/", {"pattern": "gen/", "alongside": "*.proto"}],
            "remove": ["tmp/"],
        },
    }]})
}

fn own(pair: &Pair, garden: ProjectId) -> ProjectIgnores {
    let s = pair.host.state();
    s.me.project_ignores
        .get(&garden)
        .cloned()
        .unwrap_or_default()
}

/// Accepts the rules as they show, without the lines at `without`.
fn accept(pair: &Pair, without: &[usize]) {
    let r = waiting(&pair.host);
    let s = pair.host.state();
    let p = s.project(r.items[0].project).unwrap();
    let view = review(p, &r.items[0], without, &s.me).unwrap();
    drop(s);
    let decision = Decision::Rules {
        shown: view.hash,
        without: without.to_vec(),
    };
    send(&pair.host, &r, vec![(0, decision)], "");
}

#[test]
fn a_program_reads_the_rules_and_its_edits_are_saved_once_accepted() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (pair, api, garden) = both(dh.path(), ds.path());
    let (status, told) = api.json("/v1/ignores");
    assert_eq!(status, 200, "{told}");
    assert_eq!(told["projects"][0]["project"], "garden");
    assert_eq!(told["projects"][0]["ignores"], json!(["tmp/"]));
    let everywhere = told["all_projects"]["ignores"].as_array().unwrap();
    assert!(everywhere.contains(&json!("node_modules/")), "{told}");

    let id = proposed(&api, asks());
    assert_eq!(
        own(&pair, garden).patterns,
        ["tmp/"],
        "until it is accepted"
    );
    accept(&pair, &[]);
    let now = own(&pair, garden);
    assert_eq!(now.patterns, ["coverage/"]);
    assert_eq!(now.conditional, [Conditional::new("gen/", "*.proto")]);
    let host = pair.host.state().me.name.clone();
    let told = asked(&api, &id);
    assert_eq!(told["items"][0]["kind"], "ignores");
    assert_eq!(told["items"][0]["state"], "accepted");
    assert_eq!(
        told["stdout"],
        format!("{host}'s user accepted ignore rules for garden.")
    );
    let (_, told) = api.json("/v1/ignores");
    assert_eq!(
        told["projects"][0]["ignores"],
        json!(["coverage/", {"pattern": "gen/", "alongside": "*.proto"}])
    );
}

#[test]
fn a_rule_the_user_unticks_stays_as_it_was() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (pair, api, garden) = both(dh.path(), ds.path());
    proposed(&api, asks());
    accept(&pair, &[1, 2]);
    let now = own(&pair, garden);
    assert_eq!(now.patterns, ["tmp/", "coverage/"]);
    assert!(now.conditional.is_empty());
}

/// What was accepted has to be what showed: the list changed meanwhile.
#[test]
fn a_list_edited_since_it_showed_is_not_written_over() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (pair, api, garden) = both(dh.path(), ds.path());
    proposed(&api, asks());
    let r = waiting(&pair.host);
    let s = pair.host.state();
    let p = s.project(garden).unwrap();
    let shown = review(p, &r.items[0], &[], &s.me).unwrap().hash;
    drop(s);
    let mine = ProjectIgnores {
        patterns: vec!["mine/".into()],
        conditional: Vec::new(),
    };
    pair.host
        .act(Action::SetProjectIgnores(garden, mine.clone()));
    let decision = Decision::Rules {
        shown,
        without: Vec::new(),
    };
    send(&pair.host, &r, vec![(0, decision)], "");
    assert_eq!(own(&pair, garden), mine);
    let problem = pair.host.state().proposals[0].items[0].problem.clone();
    assert!(problem.unwrap().contains("changed since it showed"));
}

#[test]
fn rules_a_program_gets_wrong_are_said_before_anyone_sees_them() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (pair, api, _) = both(dh.path(), ds.path());
    for (rules, says) in [
        (json!({"add": []}), "changes nothing"),
        (json!({"add": ["!keep.log"]}), "can't start with"),
        (json!({"add": [{"pattern": "bin/"}]}), "alongside"),
        (json!({"plus": ["a/"]}), "plus"),
    ] {
        let item = json!({"project": "garden", "reason": "Tidy.", "ignores": rules});
        let (status, answer) = propose(&api, json!({"items": [item]}));
        let why = answer["error"].as_str().unwrap_or_default();
        assert!(status == 400 && why.contains(says), "{rules}: {answer}");
    }
    assert!(pair.host.state().proposals.is_empty());
    pair.host.act(Action::SetTakeProposals(false));
    let (status, _) = api.json("/v1/ignores");
    assert_eq!(status, 403, "no rules are told while proposals are off");
}
