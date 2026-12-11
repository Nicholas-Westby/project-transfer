//! What a program can push and pull through the control API: for each
//! paired computer that answered, what it lets this one do, and each
//! project on either computer with whether it can go each way.

use crate::model::{InstanceId, Permissions, Project, ProjectId};
use crate::protocol::ProjectSummary;
use crate::transfer::link;
use serde_json::{Value, json};
use std::path::Path;

/// What a paired computer said of itself just now.
pub struct Computer<'a> {
    pub id: InstanceId,
    pub name: &'a str,
    pub allows: Permissions,
    pub projects: &'a [ProjectSummary],
    /// The projects it lets this computer pull through `Pull files`.
    pub pull_offers: &'a [ProjectId],
}

/// The list's answer. `unreachable` names the computers that didn't
/// answer, as `GET /v1/commands` does.
pub fn listed(
    here: &[Project],
    computers: &[Computer],
    unreachable: Vec<Value>,
    projects_folder: &Path,
) -> Value {
    let computers: Vec<Value> = computers.iter().map(|c| computer(here, c)).collect();
    json!({
        "computers": computers,
        "unreachable": unreachable,
        "projects_folder": projects_folder.display().to_string(),
    })
}

fn computer(here: &[Project], c: &Computer) -> Value {
    let (push, pull) = (c.allows.may_push_to_me, c.allows.may_pull_from_me);
    let mut projects = Vec::new();
    let mut matched = Vec::new();
    for p in here {
        // A project there of the same id, or the one a transfer matches
        // with it by name, which it then takes the id of.
        let same = c.projects.iter().find(|t| t.id == p.id).map(|t| t.id);
        let there = same.or_else(|| link::counterpart(here, p, c.projects));
        matched.extend(there);
        projects.push(entry(
            &p.name,
            there.unwrap_or(p.id),
            Some(p),
            there.is_some(),
            c,
        ));
    }
    for t in c.projects.iter().filter(|t| !matched.contains(&t.id)) {
        projects.push(entry(&t.name, t.id, None, true, c));
    }
    projects.sort_by_key(|e| e["project"].as_str().unwrap_or_default().to_lowercase());
    json!({
        "computer": c.name,
        "computer_id": c.id,
        "lets_push": push,
        "lets_pull": pull,
        "projects": projects,
    })
}

/// One project, by the id both computers have for it once a transfer has
/// matched them. `mine` is this computer's, if it has it.
fn entry(name: &str, id: ProjectId, mine: Option<&Project>, there: bool, c: &Computer) -> Value {
    let push = mine.is_some() && c.allows.may_push_to_me;
    let by_command = c.pull_offers.contains(&id);
    let pull = there && (c.allows.may_pull_from_me || by_command);
    let mut entry = json!({
        "project": name,
        "project_id": id,
        "here": mine.is_some(),
        "there": there,
        "push": push,
        "pull": pull,
    });
    if pull && !c.allows.may_pull_from_me {
        entry["pull_files_only"] = json!(true);
    }
    if let Some(p) = mine {
        let placed = p.folders.iter().filter_map(|f| {
            let path = f.local_path.as_ref()?;
            Some(json!({ "name": f.name, "path": path.display().to_string() }))
        });
        entry["folders"] = placed.collect();
    }
    entry
}

#[cfg(test)]
#[path = "projects_tests.rs"]
mod tests;
