//! The answer to `GET /v1/ignores`: which files a paired computer leaves
//! out of the transfers it starts, in the projects both computers have.

use crate::ignore_rules::{Conditional, IgnoreSpec};
use crate::model::InstanceId;
use crate::proposals::Layout;
use crate::protocol::ProjectSummary;
use serde_json::{Value, json};

/// The rules a project has of its own, which a proposal edits, and those
/// from that computer's Settings, which go for every project and come with
/// each: where it told of no project, nothing is said of them, rather than
/// that there are none. None from a version of the app that tells none.
pub fn listed(
    name: &str,
    id: InstanceId,
    projects: &[ProjectSummary],
    told: &[Layout],
) -> Option<Value> {
    let mut everywhere: Option<&IgnoreSpec> = None;
    let mut both = Vec::new();
    for p in projects {
        let Some(layout) = told.iter().find(|l| l.project == p.id) else {
            continue;
        };
        let rules = layout.ignores.as_ref()?;
        everywhere = Some(&rules.everywhere);
        both.push(json!({
            "project": p.name,
            "project_id": p.id,
            "ignores": as_sent(&rules.own.patterns, &rules.own.conditional),
        }));
    }
    let mut answer = json!({ "computer": name, "computer_id": id, "projects": both });
    if let Some(rules) = everywhere {
        answer["all_projects"] = json!({
            "ignores": as_sent(&rules.patterns, &rules.conditional),
            "always_include": rules.always_include,
        });
    }
    Some(answer)
}

/// Rules as a proposal writes them.
fn as_sent(patterns: &[String], conditional: &[Conditional]) -> Vec<Value> {
    let plain = patterns.iter().map(|p| json!(p));
    plain.chain(conditional.iter().map(|c| json!(c))).collect()
}
