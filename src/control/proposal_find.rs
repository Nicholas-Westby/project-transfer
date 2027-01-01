//! What a proposal a program sent names on the computer it goes to: the
//! computer, each item's project and the command a change is to, found in
//! what that computer said of itself just now. What only it can tell,
//! such as whether a name is free there, it checks itself.

use super::commands::names;
use super::http::Reply;
use super::proposal_body::{ItemBody, WhatBody};
use super::proposal_moves::moves;
use super::proposal_steps::own_or_known;
use crate::model::Peer;
use crate::proposals::{Held, ItemProblem, Kind, MAX_NOTE_CHARS, ProposedItem, SentItem, State};
use crate::protocol::{ProjectSummary, RemoteCommand};
use crate::remote_commands::{ENVIRONMENT_LABEL, PULL_FILES_LABEL, PUSH_FILES_LABEL};
use serde_json::json;
use uuid::Uuid;

/// The paired computer `given` names, by its name or its id: the only one
/// there is when the program names none.
pub fn computer<'a>(peers: &'a [Peer], given: Option<&str>) -> Result<&'a Peer, Reply> {
    let all = || {
        let each = peers.iter().map(|p| format!("`{}` ({})", p.name, p.id));
        each.collect::<Vec<_>>().join(", ")
    };
    if peers.is_empty() {
        return Err(Reply::error(
            404,
            "This computer isn't paired with any computer. Pair one in the Project Transfer \
             window first.",
        ));
    }
    let Some(given) = given else {
        return match peers {
            [one] => Ok(one),
            _ => Err(Reply::error(
                400,
                format!(
                    "Say which computer the proposal is for with \"computer\", by its name or \
                     id: this computer is paired with {}.",
                    all()
                ),
            )),
        };
    };
    let found: Vec<&Peer> = peers
        .iter()
        .filter(|p| names(given, &p.name, p.id))
        .collect();
    match found[..] {
        [one] => Ok(one),
        [] => Err(Reply::error(
            404,
            format!(
                "This computer isn't paired with a computer named `{}`. It is paired with {}.",
                given.trim(),
                all()
            ),
        )),
        _ => Err(Reply::error(
            409,
            format!(
                "This computer is paired with more than one computer named `{}`. Give its id \
                 instead: {}.",
                given.trim(),
                all()
            ),
        )),
    }
}

/// What the computer a proposal goes to said of itself just now.
pub struct There<'a> {
    pub name: &'a str,
    pub projects: &'a [ProjectSummary],
    /// The commands it runs for this computer.
    pub offered: &'a [RemoteCommand],
    /// The projects this computer has too, where it moves any command.
    /// None for an older version, which moves only what it offers.
    pub both: Option<&'a [Held]>,
    /// Whether it takes options, ignore rules and a chain's steps of other
    /// projects. An older version would leave out the options and the
    /// steps' projects and say nothing, and can't read the rules.
    pub options: bool,
    /// Whether it takes a reason, and Environment. An older version has a
    /// shorter note for the reason.
    pub reasons: bool,
    pub project_edits: bool,
}

/// Each item as it travels and as this computer keeps it, or what is
/// wrong with each item that names what isn't there.
pub fn find(
    items: &[ItemBody],
    there: &There,
) -> Result<Vec<(ProposedItem, SentItem)>, Vec<ItemProblem>> {
    let mut found = Vec::new();
    let mut problems = Vec::new();
    for (at, item) in items.iter().enumerate() {
        match one(item, there, &items[..at]) {
            Ok(pair) => found.push(pair),
            Err(problem) => problems.push(ItemProblem { item: at, problem }),
        }
    }
    match problems.is_empty() {
        true => Ok(found),
        false => Err(problems),
    }
}

fn one(
    item: &ItemBody,
    there: &There,
    earlier: &[ItemBody],
) -> Result<(ProposedItem, SentItem), String> {
    let name = there.name;
    let given = item.project.trim();
    let fits = |p: &&ProjectSummary| names(given, &p.name, p.id);
    let projects: Vec<&ProjectSummary> = there.projects.iter().filter(fits).collect();
    let listed = || {
        let all: Vec<String> = there
            .projects
            .iter()
            .map(|p| format!("`{}`", p.name))
            .collect();
        match all.is_empty() {
            true => "It has none.".to_string(),
            false => format!("Its projects: {}.", all.join(", ")),
        }
    };
    if matches!(item.what, WhatBody::Project(_)) && !there.project_edits {
        return Err(format!(
            "Update Project Transfer on {name} before proposing a project."
        ));
    }
    let creating = matches!(&item.what, WhatBody::Project(e) if e.create);
    let new = ProjectSummary {
        id: Uuid::nil(),
        name: given.to_owned(),
    };
    let p = match projects[..] {
        [] if creating => &new,
        _ if creating => {
            return Err(format!(
                "{name} already has this project. Use edit_project."
            ));
        }
        [one] => one,
        [] => {
            return Err(format!(
                "{name} has no project named `{given}`. {}",
                listed()
            ));
        }
        _ => {
            let ids: Vec<String> = projects.iter().map(|p| p.id.to_string()).collect();
            return Err(format!(
                "{name} has more than one project named `{given}`. Give its id instead: {}.",
                ids.join(", ")
            ));
        }
    };
    let ignores = matches!(item.what, WhatBody::Ignores(_));
    if !there.options && (ignores || !item.options.is_empty()) {
        let what = match ignores {
            true => "takes no proposed ignore rules",
            false => {
                "takes none of \"require_approval\", \"rate_limit_seconds\", \"hide_script\", \
                 \"run_directly\" and \"group\""
            }
        };
        return Err(format!(
            "The version of Project Transfer on {name} {what}. Ask its user to update it, or \
             leave that out."
        ));
    }
    let (kind, label, command) = match &item.what {
        WhatBody::Project(e) => {
            let kind = if e.create {
                Kind::CreateProject
            } else {
                Kind::EditProject
            };
            (kind, e.name.clone().unwrap_or_else(|| p.name.clone()), None)
        }
        WhatBody::Groups(edits) => {
            moves(edits, p, there, earlier)?;
            (Kind::Groups, "Command groups".into(), None)
        }
        WhatBody::Ignores(_) => (Kind::Ignores, "Ignore rules".into(), None),
        WhatBody::New { name, .. } => (Kind::New, name.trim().to_string(), None),
        WhatBody::NewChain { name, .. } => (Kind::NewChain, name.trim().to_string(), None),
        WhatBody::Change {
            change,
            command,
            inputs,
            chain,
            ..
        } => {
            let c = changed(change, p, there, false)?;
            let text = command.is_some() || !inputs.is_empty();
            (
                kept_kind(c, name, text, chain.is_some())?,
                c.label.clone(),
                Some(c.id),
            )
        }
        WhatBody::Delete(delete) => {
            let c = changed(delete, p, there, true)?;
            (Kind::Delete, c.label.clone(), Some(c.id))
        }
        WhatBody::PushFiles => (Kind::PushFiles, PUSH_FILES_LABEL.to_string(), None),
        WhatBody::PullFiles => (Kind::PullFiles, PULL_FILES_LABEL.to_string(), None),
        WhatBody::Environment if !there.reasons => {
            return Err(format!(
                "The version of Project Transfer on {name} has no {ENVIRONMENT_LABEL}. Ask its \
                 user to update it."
            ));
        }
        WhatBody::Environment => (Kind::Environment, ENVIRONMENT_LABEL.to_string(), None),
    };
    let sent = SentItem {
        kind,
        project: p.id,
        project_name: p.name.clone(),
        name: label,
        command,
        rejection_reason: String::new(),
        state: State::Waiting,
    };
    let of = (command.unwrap_or(Uuid::nil()), kind == Kind::ChangeChain);
    let mut wire = item.proposed(p.id, of);
    own_or_known(&mut wire.what, p, there)?;
    if !there.reasons {
        if wire.reason.chars().count() > MAX_NOTE_CHARS {
            return Err(format!(
                "The version of Project Transfer on {name} takes a reason of at most \
                 {MAX_NOTE_CHARS} characters. Say it in fewer words."
            ));
        }
        wire.note = std::mem::take(&mut wire.reason);
    }
    Ok((wire, sent))
}

/// What kind of change `c` takes: a command has a text and a chain has
/// steps, and neither becomes the other.
fn kept_kind(c: &RemoteCommand, name: &str, text: bool, steps: bool) -> Result<Kind, String> {
    let label = &c.label;
    match (&c.chain, text, steps) {
        (Some(_), true, _) => Err(format!(
            "`{label}` is a chain on {name}, with no text or inputs of its own. Give its steps in \
             \"chain\", or change the command that one of them runs."
        )),
        (Some(_), false, _) => Ok(Kind::ChangeChain),
        (None, _, true) => Err(format!(
            "`{label}` is a command on {name}, not a chain. Give its text in \"command\", or \
             propose a new chain with a \"name\" and without \"change\"."
        )),
        (None, _, false) => Ok(Kind::Change),
    }
}

/// The command a change names, among those the other computer runs for
/// this one in that project.
fn changed<'a>(
    given: &str,
    p: &ProjectSummary,
    there: &'a There,
    delete: bool,
) -> Result<&'a RemoteCommand, String> {
    let (name, given) = (there.name, given.trim());
    let in_project = |c: &&RemoteCommand| c.project == p.id && (delete || c.built_in().is_none());
    let runs: Vec<&RemoteCommand> = there.offered.iter().filter(in_project).collect();
    let found: Vec<&&RemoteCommand> = runs
        .iter()
        .filter(|c| names(given, &c.label, c.id))
        .collect();
    match found[..] {
        [one] => Ok(one),
        [] if delete => Err(format!(
            "{name} doesn't offer `{given}` in `{}` for deletion. GET /v1/commands?brief lists \
             what it offers.",
            p.name
        )),
        [] => {
            let all: Vec<String> = runs.iter().map(|c| format!("`{}`", c.label)).collect();
            let runs = match all.is_empty() {
                true => "It runs none there for this computer.".to_string(),
                false => format!("It runs {} there for this computer.", all.join(", ")),
            };
            Err(format!(
                "{name} doesn't run a command named `{given}` in `{}` for this computer, so it \
                 takes no change to it. {runs} To propose a new command, leave out \"change\".",
                p.name
            ))
        }
        _ => {
            let ids: Vec<String> = found.iter().map(|c| c.id.to_string()).collect();
            Err(format!(
                "{name} runs more than one command named `{given}` in `{}` for this computer. \
                 Give its id instead: {}.",
                p.name,
                ids.join(", ")
            ))
        }
    }
}

/// A 400 that names each item's problem, at most ten of them in words,
/// and all of them in `problems`.
pub fn problems_reply(lead: &str, problems: &[ItemProblem], items: &[ItemBody]) -> Reply {
    let named = |p: &ItemProblem| {
        let what = items.get(p.item).map(item_name).unwrap_or_default();
        format!("items[{}]{what}: {}", p.item, p.problem)
    };
    let words: Vec<String> = problems.iter().map(named).collect();
    let listed: Vec<serde_json::Value> = problems
        .iter()
        .map(|p| json!({"item": p.item, "problem": p.problem}))
        .collect();
    Reply::json(
        400,
        &json!({"error": format!("{lead} {}", words.join(" ")), "problems": listed}),
    )
}

/// " (`Tag release`)", for an item the program named.
fn item_name(item: &ItemBody) -> String {
    let name = match &item.what {
        WhatBody::New { name, .. } | WhatBody::NewChain { name, .. } => name.trim(),
        WhatBody::Change { change, .. } | WhatBody::Delete(change) => change.trim(),
        WhatBody::Project(_) => &item.project,
        WhatBody::Groups(_) => "Command groups",
        WhatBody::Ignores(_) => "Ignore rules",
        WhatBody::PullFiles => PULL_FILES_LABEL,
        WhatBody::PushFiles => PUSH_FILES_LABEL,
        WhatBody::Environment => ENVIRONMENT_LABEL,
    };
    let short: String = name.chars().take(60).collect();
    format!(" (`{short}`)")
}

#[cfg(test)]
#[path = "proposal_find_tests.rs"]
mod tests;
