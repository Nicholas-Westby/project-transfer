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
    pub push_offers: &'a [ProjectId],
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

/// A project on either computer, by the id both have for it once a
/// transfer has matched them.
pub struct Paired<'a> {
    pub name: &'a str,
    pub id: ProjectId,
    /// This computer's, if it has it.
    pub mine: Option<&'a Project>,
    /// Whether the other computer has it.
    pub there: bool,
}

/// Each project on either computer once: `here`'s, each with the one of
/// `there`'s it goes with, and then the rest of `there`'s.
pub fn paired<'a>(here: &'a [Project], there: &'a [ProjectSummary]) -> Vec<Paired<'a>> {
    let mut all = Vec::new();
    let mut matched = Vec::new();
    for p in here {
        // A project there of the same id, or the one a transfer matches
        // with it by name, which it then takes the id of.
        let same = there.iter().find(|t| t.id == p.id).map(|t| t.id);
        let theirs = same.or_else(|| link::counterpart(here, p, there));
        matched.extend(theirs);
        all.push(Paired {
            name: &p.name,
            id: theirs.unwrap_or(p.id),
            mine: Some(p),
            there: theirs.is_some(),
        });
    }
    for t in there.iter().filter(|t| !matched.contains(&t.id)) {
        all.push(Paired {
            name: &t.name,
            id: t.id,
            mine: None,
            there: true,
        });
    }
    all
}

fn computer(here: &[Project], c: &Computer) -> Value {
    let (push, pull) = (c.allows.may_push_to_me, c.allows.may_pull_from_me);
    let both = paired(here, c.projects);
    let mut projects: Vec<Value> = both.iter().map(|p| entry(p, c)).collect();
    projects.sort_by_key(|e| e["project"].as_str().unwrap_or_default().to_lowercase());
    json!({
        "computer": c.name,
        "computer_id": c.id,
        "lets_push": push,
        "lets_pull": pull,
        "projects": projects,
    })
}

/// Whether `c` lets this computer push `p` to it, and pull it from it.
pub fn ways(p: &Paired, c: &Computer) -> (bool, bool) {
    let push = p.mine.is_some() && (c.allows.may_push_to_me || c.push_offers.contains(&p.id));
    let by_command = c.pull_offers.contains(&p.id);
    let pull = p.there && (c.allows.may_pull_from_me || by_command);
    (push, pull)
}

/// One project, by the id both computers have for it once a transfer has
/// matched them.
fn entry(p: &Paired, c: &Computer) -> Value {
    let (push, pull) = ways(p, c);
    let mine = p.mine;
    let mut entry = json!({
        "project": p.name,
        "project_id": p.id,
        "here": mine.is_some(),
        "there": p.there,
        "push": push,
        "pull": pull,
    });
    if push && !c.allows.may_push_to_me {
        entry["push_files_only"] = json!(true);
    }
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
