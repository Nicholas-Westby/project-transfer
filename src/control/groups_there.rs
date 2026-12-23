//! The answer to `GET /v1/groups?computer=…`: how a paired computer
//! arranges its commands in the projects both computers have.

use crate::model::InstanceId;
use crate::proposals::Layout;
use crate::protocol::ProjectSummary;
use serde_json::{Value, json};

/// What the computer `name` told, in the order and by the names it lists
/// its projects.
pub fn listed(name: &str, id: InstanceId, projects: &[ProjectSummary], told: &[Layout]) -> Value {
    let both = projects.iter().filter_map(|p| {
        let layout = told.iter().find(|l| l.project == p.id)?;
        Some(json!({
            "project": p.name,
            "project_id": p.id,
            "groups": layout.groups,
            "ungrouped": layout.ungrouped,
        }))
    });
    let both: Vec<Value> = both.collect();
    json!({ "computer": name, "computer_id": id, "projects": both })
}
