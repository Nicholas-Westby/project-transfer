//! The help's part on another computer's command groups, held to what the
//! API reads and answers.

use super::tests::{examples, text};
use crate::control::groups_there::listed;
use crate::control::query::Query;
use crate::proposals::{Layout, ToldGroup, ToldRow};
use crate::protocol::ProjectSummary;
use serde_json::Value;
use uuid::Uuid;

/// `v` without its ids, which the help shortens.
fn without_ids(v: &Value) -> Value {
    match v {
        Value::Object(o) => o
            .iter()
            .filter(|(key, _)| *key != "id" && !key.ends_with("_id"))
            .map(|(key, v)| (key.clone(), without_ids(v)))
            .collect(),
        Value::Array(all) => all.iter().map(without_ids).collect(),
        other => other.clone(),
    }
}

#[test]
fn the_list_of_groups_shown_is_the_one_the_api_gives() {
    let id = Uuid::nil();
    let row = |name: &str| ToldRow {
        id,
        name: name.into(),
    };
    let told = Layout {
        project: id,
        groups: vec![
            ToldGroup {
                name: "Build".into(),
                commands: vec![],
            },
            ToldGroup {
                name: "Build > Release".into(),
                commands: vec![row("Deploy")],
            },
        ],
        ungrouped: vec![row("API token")],
        ignores: None,
    };
    let projects = [ProjectSummary {
        id,
        name: "garden-planner".into(),
    }];
    let real = listed("Desktop Swift Heron", id, &projects, &[told]);
    let shown = examples()
        .into_iter()
        .find(|b| !b["projects"][0]["ungrouped"].is_null())
        .expect("the help shows a list of groups");
    assert_eq!(without_ids(&shown), without_ids(&real));
    for with_id in [
        &shown,
        &shown["projects"][0],
        &shown["projects"][0]["ungrouped"][0],
    ] {
        let ids = with_id.as_object().unwrap().keys();
        assert_eq!(ids.filter(|k| k.ends_with("id")).count(), 1, "{with_id}");
    }
}

#[test]
fn the_call_shown_names_the_computer_as_the_api_reads_it() {
    let text = text();
    let call = text
        .lines()
        .find(|l| l.contains("api /v1/groups -G"))
        .expect("the help shows the call");
    let given = call.split("--data-urlencode ").nth(1).unwrap();
    // As curl sends it.
    let sent = given.trim_matches('"').replace(' ', "%20");
    let read = Query::read(&sent, &["computer"]).unwrap();
    let read = read.get("computer").map(String::from);
    assert_eq!(read.as_deref(), Some("Desktop Swift Heron"));
}
