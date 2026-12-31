//! The names in what another computer sends, made plain as it arrives
//! (`crate::plain`), so nothing behind the connection holds one as it came.
//! Only names: paths, file names, the text a command runs, descriptions
//! and sentences stay as they were sent, as each means just what it says.
//! A proposal is left whole too: its receiver checks it and turns away
//! what it can't take, with reasons the proposing program can act on.

use super::{Request, Response};
use crate::chain::{Item, Shown, number, titled};
use crate::model::{Command, Project, ProjectId, SharedCommand};
use crate::plain;
use crate::proposals::{Layouts, tidy_preferences};

impl Request {
    /// As this computer takes it in: the names in it made plain.
    pub fn made_plain(mut self) -> Request {
        match &mut self {
            Request::Hello { id, name, .. } => *name = plain::computer(name, *id),
            Request::Manifest {
                project,
                folder,
                folder_name,
                project_name,
                ..
            } => {
                *folder_name = plain::folder(folder_name, *folder);
                *project_name = plain::project(project_name, *project);
            }
            Request::BeginPush { project, .. } | Request::SyncProject { project, .. } => {
                project_made_plain(project);
            }
            Request::ExchangeCommands {
                commands, shared, ..
            } => {
                commands.iter_mut().for_each(command_made_plain);
                shared.iter_mut().flatten().for_each(shared_made_plain);
            }
            _ => {}
        }
        self
    }
}

impl Response {
    /// As this computer takes it in: the names in it made plain. `asked`
    /// is the request it answers, if known, which names the project a
    /// project answer is about.
    pub fn made_plain(mut self, asked: Option<&Request>) -> Response {
        match &mut self {
            Response::Hello { id, name, .. } => *name = plain::computer(name, *id),
            Response::Status {
                projects,
                reachable,
                remote_commands,
                proposal_preferences,
                ..
            } => {
                *proposal_preferences = tidy_preferences(proposal_preferences);
                for p in projects {
                    p.name = plain::project(&p.name, p.id);
                }
                for r in reachable {
                    r.name = plain::computer(&r.name, r.id);
                }
                for c in remote_commands.iter_mut().flatten() {
                    c.project_name = plain::project(&c.project_name, c.project);
                    c.label = plain::command(&c.label, c.id);
                    if let Some(outline) = &mut c.chain {
                        steps_made_plain(&mut outline.chain.steps, "");
                    }
                }
            }
            Response::ProjectInfo(Some(p)) => {
                // Read without its question, which never happens, it goes
                // by its main folder.
                let id = asked.and_then(project_of).unwrap_or(p.primary);
                p.name = plain::project(&p.name, id);
                for f in &mut p.folders {
                    f.name = plain::folder(&f.name, f.id);
                }
            }
            Response::CommandGroups(Layouts::Of(all)) => {
                for l in all {
                    let mut rows: Vec<_> = l.ungrouped.iter_mut().collect();
                    for g in &mut l.groups {
                        g.name = plain::groups(&g.name);
                        rows.extend(&mut g.commands);
                    }
                    for r in rows {
                        r.name = plain::command(&r.name, r.id);
                    }
                    if let Some(told) = &mut l.ignores {
                        told.made_plain();
                    }
                }
            }
            Response::Commands(commands) => commands.iter_mut().for_each(command_made_plain),
            Response::CommandsWithShared { commands, shared } => {
                commands.iter_mut().for_each(command_made_plain);
                shared.iter_mut().for_each(shared_made_plain);
            }
            _ => {}
        }
        self
    }
}

/// The names in a chain: its groups', which may have none, and its
/// commands', where one that shows nothing goes by the step's number. The
/// name of a command of another project comes with that project's, for a
/// version of the app that reads no field for it.
fn steps_made_plain(items: &mut [Item<Shown>], within: &str) {
    for (n, item) in items.iter_mut().enumerate() {
        let number = number(within, n);
        match item {
            Item::Step(s) => {
                let c = &mut s.command;
                let whose = c
                    .project
                    .as_deref()
                    .map(|project| titled("", Some(project)));
                let alone = whose.and_then(|whose| c.label.strip_suffix(whose.as_str()));
                let name = plain::name(alone.unwrap_or(&c.label));
                c.label = match name.is_empty() {
                    true => format!("Step {number}"),
                    false => name,
                };
                if let Some(with) = c.built_in.as_mut().and_then(|b| b.with.as_mut()) {
                    let name = plain::name(&with.name);
                    // Which computer that is, is no business of this one.
                    with.id = Default::default();
                    with.name = match name.is_empty() {
                        true => "another computer".into(),
                        false => name,
                    };
                }
                c.project = c.project.as_deref().map(|project| {
                    let name = plain::name(project);
                    match name.is_empty() {
                        true => "Unnamed project".into(),
                        false => name,
                    }
                });
            }
            Item::Group(g) => {
                g.name = plain::name(&g.name);
                steps_made_plain(&mut g.steps, &number);
            }
        }
    }
}

/// The project a request that a project answer follows is about.
fn project_of(asked: &Request) -> Option<ProjectId> {
    match asked {
        Request::ProjectInfo { project } => Some(*project),
        Request::SyncProject { project, .. } | Request::BeginPush { project, .. } => {
            Some(project.id)
        }
        _ => None,
    }
}

fn project_made_plain(p: &mut Project) {
    p.name = plain::project(&p.name, p.id);
    for f in &mut p.folders {
        f.name = plain::folder(&f.name, f.id);
    }
    p.commands.iter_mut().for_each(command_made_plain);
}

fn command_made_plain(c: &mut Command) {
    c.label = label(&c.label, c.id, c.deleted);
}

fn shared_made_plain(s: &mut SharedCommand) {
    s.label = label(&s.label, s.id, s.deleted);
}

/// A command's name made plain. One deleted there travels with none of
/// its text and is kept so: no name stands in for the one it lost.
fn label(label: &str, id: uuid::Uuid, deleted: bool) -> String {
    match deleted {
        true => plain::name(label),
        false => plain::command(label, id),
    }
}

#[cfg(test)]
#[path = "protocol_plain_tests.rs"]
mod tests;
