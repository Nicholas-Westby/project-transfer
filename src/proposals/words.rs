//! What the window and the activity strip call an item of a proposal.

use super::{ChainChange, Change, Item, Kind, NewChain, NewCommand, What, command};
use crate::model::Project;
use crate::remote_commands::{ENVIRONMENT_LABEL, PULL_FILES_LABEL, PUSH_FILES_LABEL};

/// What `me`, a computer whose user takes no proposals, answers a program
/// that is to try what it did `again` once they do.
pub fn off(me: &str, again: &str) -> String {
    format!(
        "{me}'s user doesn't take proposed commands: \"Let paired computers propose commands\" \
         is off in Project Transfer's Settings there. Ask them to turn it on, then {again}."
    )
}

/// "`Tag release`", "the change to `API token`", "`Pull files` for
/// `Site`".
pub fn item_name(item: &Item, projects: &[Project]) -> String {
    match &item.what {
        What::New(NewCommand { label, .. }) | What::NewChain(NewChain { label, .. }) => {
            format!("`{label}`")
        }
        What::Change(Change { command: id, .. })
        | What::ChangeChain(ChainChange { command: id, .. }) => {
            match command(projects, item, *id) {
                Some(c) => format!("the change to `{}`", c.label),
                None => "a change to a command that is gone".into(),
            }
        }
        What::Delete { .. } => format!("the deletion of `{}`", command_name(item, projects)),
        What::Project(e) => {
            let what = match e.create {
                true => "the new project",
                false => "the changes to project",
            };
            format!("{what} `{}`", command_name(item, projects))
        }
        What::Groups(_)
        | What::Ignores(_)
        | What::PullFiles
        | What::PushFiles
        | What::Environment => {
            let label = command_name(item, projects);
            let p = projects.iter().find(|p| p.id == item.project);
            match p {
                Some(p) => format!("`{label}` for `{}`", p.name),
                None => format!("`{label}`"),
            }
        }
    }
}

/// The name of the command an item is about, without quotes: the one it
/// proposes, or was saved as after a revision, or the one a change is to.
/// Of a project, the name it has here, or would have.
pub fn command_name(item: &Item, projects: &[Project]) -> String {
    match &item.what {
        What::New(NewCommand { label, .. }) | What::NewChain(NewChain { label, .. }) => {
            let saved = match item.state {
                super::State::Accepted { command: id } => command(projects, item, id),
                _ => None,
            };
            saved.map_or(label, |c| &c.label).clone()
        }
        What::Change(Change { command: id, .. })
        | What::ChangeChain(ChainChange { command: id, .. }) => command(projects, item, *id)
            .map_or_else(|| "a command that is gone".into(), |c| c.label.clone()),
        What::Delete { command: id, label } => {
            command(projects, item, *id).map_or_else(|| label.clone(), |c| c.label.clone())
        }
        What::PullFiles => PULL_FILES_LABEL.into(),
        What::Project(e) => {
            let here = projects.iter().find(|p| p.id == item.project);
            let proposed = e.name.as_deref().unwrap_or("a project that is gone");
            here.map_or(proposed, |p| &p.name).to_string()
        }
        What::Groups(_) => "Command groups".into(),
        What::Ignores(_) => "Ignore rules".into(),
        What::PushFiles => PUSH_FILES_LABEL.into(),
        What::Environment => ENVIRONMENT_LABEL.into(),
    }
}

/// What a proposal holds, by kind: "a new command", "2 new commands and
/// 1 change", "Pull files for a project".
pub fn kinds_said(kinds: &[Kind]) -> String {
    if let [one] = kinds {
        return match one {
            Kind::CreateProject => "a new project",
            Kind::EditProject => "changes to a project",
            Kind::Groups => "a change to command groups",
            Kind::Ignores => "ignore rules for a project",
            Kind::New => "a new command",
            Kind::Change => "a change to a command",
            Kind::NewChain => "a new chain",
            Kind::ChangeChain => "a change to a chain",
            Kind::Delete => "a command deletion",
            Kind::PullFiles => "Pull files for a project",
            Kind::PushFiles => "Push files for a project",
            Kind::Environment => "Environment for a project",
        }
        .into();
    }
    let n = |kind: Kind| kinds.iter().filter(|k| **k == kind).count();
    let mut parts = Vec::new();
    match n(Kind::New) {
        0 => {}
        1 => parts.push("1 new command".to_string()),
        k => parts.push(format!("{k} new commands")),
    }
    match n(Kind::NewChain) {
        0 => {}
        1 => parts.push("1 new chain".to_string()),
        k => parts.push(format!("{k} new chains")),
    }
    match n(Kind::Change) + n(Kind::ChangeChain) {
        0 => {}
        1 => parts.push("1 change".to_string()),
        k => parts.push(format!("{k} changes")),
    }
    match n(Kind::CreateProject) {
        0 => {}
        1 => parts.push("1 new project".to_string()),
        k => parts.push(format!("{k} new projects")),
    }
    match n(Kind::EditProject) {
        0 => {}
        1 => parts.push("changes to a project".into()),
        k => parts.push(format!("changes to {k} projects")),
    }
    match n(Kind::Groups) {
        0 => {}
        1 => parts.push("a change to command groups".into()),
        k => parts.push(format!("group changes in {k} projects")),
    }
    match n(Kind::Ignores) {
        0 => {}
        1 => parts.push("ignore rules for a project".into()),
        k => parts.push(format!("ignore rules for {k} projects")),
    }
    match n(Kind::Delete) {
        0 => {}
        1 => parts.push("1 deletion".to_string()),
        k => parts.push(format!("{k} deletions")),
    }
    for (kind, label) in [
        (Kind::PushFiles, PUSH_FILES_LABEL),
        (Kind::PullFiles, PULL_FILES_LABEL),
        (Kind::Environment, ENVIRONMENT_LABEL),
    ] {
        match n(kind) {
            0 => {}
            1 => parts.push(label.to_string()),
            k => parts.push(format!("{label} for {k} projects")),
        }
    }
    crate::core::name_list(&parts)
}

/// Why an item can't be accepted yet that `does` something with the
/// commands `names`, which other items add or change. By name: items have
/// no numbers where they show.
pub(super) fn waits(does: &str, names: &[String]) -> Option<String> {
    let those = match names {
        [] => return None,
        [_] => "that one",
        _ => "those",
    };
    let names: Vec<String> = names.iter().map(|n| crate::plain::code(n)).collect();
    let names = crate::core::name_list(&names);
    Some(format!(
        "{does} {names}. Accept {those} first, or accept all together."
    ))
}
