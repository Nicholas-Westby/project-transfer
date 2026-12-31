//! Manage the same per-project arrangement as Organize. The peer id is
//! part of a remote row's identity even when both copies share a command id.
use super::{Core, UiState, remote_offers::Asking};
use crate::control::http::Reply;
use crate::model::{
    Project,
    groups::{self, Change, CommandOrder, Invalid, Past, Row},
    outline,
};
use crate::plain;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Edit {
    project: String,
    #[serde(flatten)]
    action: Change,
}

impl Core {
    pub(super) async fn groups_reply(&self) -> Reply {
        self.ask_around(Asking::Projects).await;
        let s = self.ui.lock();
        let projects = s.projects.iter().map(|p| {
            let mut order = s.me.command_order.get(&p.id).cloned().unwrap_or_default();
            describe(p, &rows(&s, p), &mut order)
        });
        Reply::json(200, &json!({ "projects": projects.collect::<Vec<_>>() }))
    }

    pub(super) async fn group_edit_reply(&self, body: &[u8]) -> Reply {
        let edit: Edit = match serde_json::from_slice(body) {
            Ok(edit) => edit,
            Err(e) => {
                let why = format!("Invalid group edit. {e}. See GET /v1/help?topic=groups.");
                return Reply::error(400, why);
            }
        };
        self.ask_around(Asking::Projects).await;
        let (project, rows) = {
            let s = self.ui.lock();
            let found: Vec<_> = s
                .projects
                .iter()
                .filter(|p| plain::names(&edit.project, &p.name, p.id))
                .collect();
            match found.as_slice() {
                [p] => ((*p).clone(), rows(&s, p)),
                [] => {
                    let why = "Choose a local project from GET /v1/groups?brief.";
                    return Reply::error(404, why);
                }
                _ => return Reply::error(409, "Several projects match. Use the project id."),
            }
        };
        // Apply under the settings write lock so simultaneous calls build on
        // the last saved order, including edits made in the desktop window.
        let mut answer = None;
        let saved = self
            .update_settings(|s| {
                let mut order = s
                    .command_order
                    .get(&project.id)
                    .cloned()
                    .unwrap_or_default();
                order.include(&rows.iter().map(|r| r.key).collect::<Vec<_>>());
                answer = Some(match change(&mut order, &rows, edit.action) {
                    Err(reply) => reply,
                    Ok(()) => {
                        let result = describe(&project, &rows, &mut order);
                        s.command_order.insert(project.id, order);
                        Reply::json(200, &result)
                    }
                });
            })
            .await;
        match saved {
            Ok(_) => answer.expect("settings closure ran"),
            Err(e) => Reply::error(500, format!("Could not save groups. {e:#}")),
        }
    }
}

struct Entry {
    key: Row,
    name: String,
    computer: Option<String>,
}

fn rows(s: &UiState, p: &Project) -> Vec<Entry> {
    let mut rows: Vec<_> = p
        .commands
        .iter()
        .filter(|c| !c.deleted)
        .map(|c| Entry {
            key: Row::Here(c.id),
            name: c.label.clone(),
            computer: None,
        })
        .collect();
    for peer in &s.peers {
        if let Some(all) = s.remote_commands.get(&peer.peer.id) {
            for c in s.for_project(p, all) {
                rows.push(Entry {
                    key: Row::There(peer.peer.id, c.id),
                    name: c.label.clone(),
                    computer: Some(peer.peer.name.clone()),
                });
            }
        }
    }
    rows
}

fn describe(p: &Project, rows: &[Entry], order: &mut CommandOrder) -> Value {
    order.include(&rows.iter().map(|r| r.key).collect::<Vec<_>>());
    let entries = |list: &[Row]| {
        list.iter()
            .map(|key| {
                let row = rows.iter().find(|r| &r.key == key);
                let (id, peer) = match key {
                    Row::Here(id) => (id, None),
                    Row::There(peer, id) => (id, Some(peer)),
                };
                json!({"id": id, "name": row.map(|r| &r.name), "computer_id": peer,
                "computer": row.and_then(|r| r.computer.as_deref())})
            })
            .collect::<Vec<_>>()
    };
    let groups: Vec<_> = order
        .groups
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let name = outline::full_name(&order.groups, i);
            json!({"name": name, "commands": entries(&g.rows)})
        })
        .collect();
    json!({"project": p.name, "project_id": p.id, "alphabetical": order.alphabetical,
        "groups": groups, "ungrouped": entries(&order.loose)})
}

fn change(order: &mut CommandOrder, rows: &[Entry], action: Change) -> Result<(), Reply> {
    groups::apply(order, action, Past::Refused, |command, computer| {
        let found: Vec<_> = rows
            .iter()
            .filter(|r| {
                let id = match r.key {
                    Row::Here(id) if computer.is_none() => id,
                    Row::There(peer, id)
                        if computer.is_some_and(|c| {
                            plain::names(c, r.computer.as_deref().unwrap_or_default(), peer)
                        }) =>
                    {
                        id
                    }
                    _ => return false,
                };
                plain::names(command, &r.name, id)
            })
            .collect();
        let key = match found.as_slice() {
            [r] => r.key,
            [] => {
                return Err(Invalid::new(
                    404,
                    "No matching command. Include computer for a remote command.",
                ));
            }
            _ => {
                return Err(Invalid::new(
                    409,
                    "Several commands match. Use the command and computer ids.",
                ));
            }
        };
        Ok(key)
    })
    .map_err(|e| match e {
        Invalid::Other(code, why) => Reply::error(code, why),
        Invalid::Position(len) => Reply::error(400, format!("Choose a position from 1 to {len}.")),
    })
}
