//! The short forms of the API's answers, for a program that reads all it
//! is answered, as an AI assistant does: every id and field there takes
//! room from what it works on. A list has the names alone, from which it
//! asks for the whole entry of the one it needs, and the answer to a run
//! says how it went.

use super::commands::Offered;
use super::http::Reply;
use super::query::Query;
use crate::plain::{names, same};
use serde_json::{Map, Value, json};
use uuid::Uuid;

mod length;
pub(super) use length::last_from;
pub use length::{LINES_LEFT_OUT, Length, answer, last_lines};

/// The list `reply` as `query` asks for it: with the one project that it
/// names, and in the short form that `short` gives it.
pub fn list(reply: Reply, query: &Query, short: impl Fn(&Value) -> Value) -> Reply {
    let project = query.get("project");
    if project.is_none() && !query.brief() {
        return reply;
    }
    reworked(reply, |mut list| {
        if let Some(given) = project
            && !only_project(&mut list, given)
        {
            return Err(no_project(given, &list["unreachable"]));
        }
        Ok(match query.brief() {
            true => short(&list),
            false => list,
        })
    })
}

/// Says that nothing in a list has the project `given`, but for what the
/// computers in `silent` could have.
fn no_project(given: &str, silent: &Value) -> Reply {
    let given = given.trim();
    let why = format!("No project in this list is named `{given}`.");
    let silent = each(silent, |s| s["computer"].clone());
    let silent: Vec<&str> = silent.iter().filter_map(Value::as_str).collect();
    match silent.is_empty() {
        true => Reply::error(
            404,
            format!("{why} Without \"project\" after the ? it has all of them."),
        ),
        false => Reply::error(
            502,
            format!(
                "{why} These paired computers didn't answer, and may have it: {}.",
                silent.join(", ")
            ),
        ),
    }
}

/// `reply` with what it answers reworked, unless it is an error.
pub fn reworked(reply: Reply, rework: impl FnOnce(Value) -> Result<Value, Reply>) -> Reply {
    if reply.status != 200 {
        return reply;
    }
    match serde_json::from_slice(&reply.body).map(rework) {
        Ok(Ok(answer)) => Reply::json(200, &answer),
        Ok(Err(refused)) => refused,
        Err(_) => reply,
    }
}

/// Keeps of the projects in `list`, those of each computer in it
/// included, the ones that `given` names. False where there is none.
fn only_project(list: &mut Value, given: &str) -> bool {
    let mut found = false;
    // Not `list["projects"]`, which adds a field that isn't there.
    if let Some(projects) = list.get_mut("projects").and_then(Value::as_array_mut) {
        projects.retain(|p| {
            let id = p["project_id"].as_str().and_then(|id| id.parse().ok());
            let name = p["project"].as_str().unwrap_or_default();
            names(given, name, id.unwrap_or(Uuid::nil()))
        });
        found = !projects.is_empty();
    }
    let computers = list.get_mut("computers").and_then(Value::as_array_mut);
    for computer in computers.into_iter().flatten() {
        found |= only_project(computer, given);
    }
    found
}

/// The names of `offers`, under their computers and projects, each in the
/// order it comes. A name that another one beside it has leads to neither,
/// and so has its id with it.
pub fn commands<'a>(offers: impl Iterator<Item = &'a Offered>, unreachable: &[Value]) -> Value {
    let label = |o: &Offered| o.command.label.clone();
    let of_project = |all: Vec<&Offered>| {
        let labels: Vec<String> = all.iter().map(|o| label(o)).collect();
        let names = all.iter().map(|o| match shared(&o.command.label, &labels) {
            true => json!({ "name": o.command.label, "id": o.command.id }),
            false => json!(o.command.label),
        });
        let first = &all[0].command;
        let mut entry = json!({
            "project": first.project_name,
            "commands": names.collect::<Vec<_>>(),
        });
        // A run of one waits for a person, for minutes where nobody is there.
        let gated = all.iter().filter(|o| o.command.gated);
        let gated: Vec<String> = gated.map(|o| label(o)).collect();
        if !gated.is_empty() {
            entry["gated"] = json!(gated);
        }
        entry
    };
    let of_computer = |all: Vec<&Offered>| {
        let projects = by(all.iter().copied(), |o| o.command.project);
        let of = |ps: &Vec<&Offered>| ps[0].command.project_name.clone();
        let names: Vec<String> = projects.iter().map(of).collect();
        let entry = |all: Vec<&Offered>| {
            let of = &all[0].command;
            let (id, twice) = (of.project, shared(&of.project_name, &names));
            let mut entry = of_project(all);
            if twice {
                entry["project_id"] = json!(id);
            }
            entry
        };
        let projects: Vec<Value> = projects.into_iter().map(entry).collect();
        json!({
            "computer": all[0].computer_name,
            "computer_id": all[0].computer,
            "projects": projects,
        })
    };
    let computers = by(offers, |o| o.computer).into_iter().map(of_computer);
    let computers: Vec<Value> = computers.collect();
    of_computers(computers, unreachable)
}

/// Whether `name` is that of several in `all`, which hold it too.
fn shared(name: &str, all: &[String]) -> bool {
    all.iter().filter(|n| same(n, name)).count() > 1
}

/// The short list of `computers`, each with its id, which goes where its
/// name does, and the names of those that didn't answer, if any.
fn of_computers(mut computers: Vec<Value>, unreachable: &[Value]) -> Value {
    let name = |c: &Value| c["computer"].as_str().unwrap_or_default().to_string();
    let names: Vec<String> = computers.iter().chain(unreachable).map(name).collect();
    for c in &mut computers {
        if !shared(&name(c), &names)
            && let Some(fields) = c.as_object_mut()
        {
            fields.remove("computer_id");
        }
    }
    let mut out = json!({ "computers": computers });
    if !unreachable.is_empty() {
        let silent = unreachable.iter().map(|s| match shared(&name(s), &names) {
            true => json!({ "computer": s["computer"], "computer_id": s["computer_id"] }),
            false => s["computer"].clone(),
        });
        out["unreachable"] = silent.collect();
    }
    out
}

/// `all` in groups that have one `key`, none of them empty.
fn by<'a>(
    all: impl Iterator<Item = &'a Offered>,
    key: impl Fn(&Offered) -> Uuid,
) -> Vec<Vec<&'a Offered>> {
    let mut groups: Vec<Vec<&Offered>> = Vec::new();
    for o in all {
        match groups.iter_mut().find(|g| key(g[0]) == key(o)) {
            Some(group) => group.push(o),
            None => groups.push(vec![o]),
        }
    }
    groups
}

/// Of the whole list of projects, `full`, the names of those that can be
/// pushed to each computer and of those that can be pulled from it.
pub fn projects(full: &Value) -> Value {
    let computers = each(&full["computers"], |c| {
        let going = |way: &str| {
            let all = c["projects"].as_array().into_iter().flatten();
            let can = all.filter(|p| p[way] == true);
            can.map(|p| p["project"].clone()).collect::<Vec<_>>()
        };
        json!({
            "computer": c["computer"],
            "computer_id": c["computer_id"],
            "push": going("push"),
            "pull": going("pull"),
        })
    });
    let silent = full["unreachable"].as_array();
    of_computers(computers, silent.map_or(&[], Vec::as_slice))
}

/// Of a proposal, `full`, or a list of them, where each stands: what it
/// says in words names its items and the reply.
pub fn proposals(full: &Value) -> Value {
    if full["proposals"].is_array() {
        return json!({ "proposals": each(&full["proposals"], proposals) });
    }
    let mut short = Map::new();
    for key in ["id", "computer", "state", "stdout", "unreachable"] {
        if let Some(value) = full.get(key) {
            short.insert(key.into(), value.clone());
        }
    }
    Value::Object(short)
}

/// Of a layout of command groups, `full`, this computer's or a paired
/// one's, the names. A paired computer's command among this one's own
/// keeps that computer's name, as a program needs it to move the row.
pub fn groups(full: &Value) -> Value {
    let row = |r: &Value| match r["computer"].is_string() {
        true => json!({ "name": r["name"], "computer": r["computer"] }),
        false => r["name"].clone(),
    };
    let projects = each(&full["projects"], |p| {
        let groups = each(
            &p["groups"],
            |g| json!({ "name": g["name"], "commands": each(&g["commands"], row) }),
        );
        json!({
            "project": p["project"],
            "groups": groups,
            "ungrouped": each(&p["ungrouped"], row),
        })
    });
    json!({ "projects": projects })
}

/// Of the list of notes, `full`, what tells them apart, without what they
/// say.
pub fn notes(full: &Value) -> Value {
    let notes = each(&full["notes"], |n| {
        let mut note = json!({ "id": n["id"], "name": n["name"], "version": n["version"] });
        if n["sender"].is_string() {
            note["sender"] = n["sender"].clone();
        }
        note
    });
    let sent = each(
        &full["sent"],
        |n| json!({ "id": n["id"], "name": n["name"], "computer": n["computer"] }),
    );
    json!({ "notes": notes, "sent": sent })
}

fn each(all: &Value, short: impl Fn(&Value) -> Value) -> Vec<Value> {
    all.as_array().into_iter().flatten().map(short).collect()
}

#[cfg(test)]
#[path = "brief_tests.rs"]
mod tests;
