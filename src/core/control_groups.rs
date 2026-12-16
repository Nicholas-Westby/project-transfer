//! Manage the same per-project arrangement as Organize. The peer id is
//! part of a remote row's identity even when both copies share a command id.
use super::{Core, UiState, remote_offers::Asking};
use crate::control::http::Reply;
use crate::model::{
    Project,
    groups::{CommandOrder, Group, Row},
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

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Change {
    Create {
        group: String,
    },
    Rename {
        group: String,
        name: String,
    },
    Delete {
        group: String,
    },
    Move {
        command: String,
        computer: Option<String>,
        group: String,
        position: Option<usize>,
    },
    Reorder {
        group: String,
        position: usize,
    },
    Sort {
        alphabetical: bool,
    },
}

impl Core {
    pub(super) async fn groups_reply(&self, body: Option<&[u8]>) -> Reply {
        let edit: Option<Edit> = match body.map(serde_json::from_slice).transpose() {
            Ok(edit) => edit,
            Err(e) => return Reply::error(400, format!("Invalid group edit. {e}")),
        };
        self.ask_around(Asking::Projects).await;
        let Some(edit) = edit else {
            let s = self.ui.lock();
            let projects: Vec<_> = s
                .projects
                .iter()
                .map(|p| {
                    let rows = rows(&s, p);
                    let mut order = s.me.command_order.get(&p.id).cloned().unwrap_or_default();
                    describe(p, &rows, &mut order)
                })
                .collect();
            return Reply::json(200, &json!({"projects": projects}));
        };
        let (project, rows) = {
            let s = self.ui.lock();
            let found: Vec<_> = s
                .projects
                .iter()
                .filter(|p| plain::names(&edit.project, &p.name, p.id))
                .collect();
            match found.as_slice() {
                [p] => ((*p).clone(), rows(&s, p)),
                [] => return Reply::error(404, "Choose a local project from GET /v1/groups."),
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
        .map(|g| json!({"name": g.name, "commands": entries(&g.rows)}))
        .collect();
    json!({"project": p.name, "project_id": p.id, "alphabetical": order.alphabetical,
        "groups": groups, "ungrouped": entries(&order.loose)})
}

fn change(order: &mut CommandOrder, rows: &[Entry], action: Change) -> Result<(), Reply> {
    let index = |name: &str| {
        order
            .groups
            .iter()
            .position(|g| g.name.trim().to_lowercase() == name.trim().to_lowercase())
            .ok_or_else(|| Reply::error(404, "No such group. Check GET /v1/groups."))
    };
    let valid = |name: &str| {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 60 || plain::name(name) != name {
            return Err(Reply::error(
                400,
                "Use 1 to 60 visible characters for a group name.",
            ));
        }
        Ok(name.to_string())
    };
    let position = |n: usize, len: usize| {
        if n == 0 || n > len {
            Err(Reply::error(
                400,
                format!("Choose a position from 1 to {len}."),
            ))
        } else {
            Ok(n - 1)
        }
    };
    match action {
        Change::Create { group } => {
            let color = order.next_color();
            order.groups.push(Group {
                name: valid(&group)?,
                color,
                rows: vec![],
            });
        }
        Change::Rename { group, name } => {
            let i = index(&group)?;
            order.groups[i].name = valid(&name)?;
        }
        Change::Delete { group } => {
            let i = index(&group)?;
            order.loose.extend(order.groups.remove(i).rows);
        }
        Change::Reorder { group, position: n } => {
            let i = index(&group)?;
            let to = position(n, order.groups.len())?;
            let g = order.groups.remove(i);
            order.groups.insert(to, g);
        }
        Change::Sort { alphabetical } => order.alphabetical = alphabetical,
        Change::Move {
            command,
            computer,
            group,
            position: n,
        } => {
            let to = if group.trim().eq_ignore_ascii_case("ungrouped") {
                order.groups.len()
            } else {
                index(&group)?
            };
            let found: Vec<_> = rows
                .iter()
                .filter(|r| {
                    let id = match r.key {
                        Row::Here(id) if computer.is_none() => id,
                        Row::There(peer, id)
                            if computer.as_deref().is_some_and(|c| {
                                plain::names(c, r.computer.as_deref().unwrap_or_default(), peer)
                            }) =>
                        {
                            id
                        }
                        _ => return false,
                    };
                    plain::names(&command, &r.name, id)
                })
                .collect();
            let key = match found.as_slice() {
                [r] => r.key,
                [] => {
                    return Err(Reply::error(
                        404,
                        "No matching command. Include computer for a remote command.",
                    ));
                }
                _ => {
                    return Err(Reply::error(
                        409,
                        "Several commands match. Use the command and computer ids.",
                    ));
                }
            };
            order.move_to(key, to);
            if let Some(n) = n {
                let list = order.list(to);
                let at = position(n, list.len())?;
                list.pop();
                list.insert(at, key);
            }
        }
    }
    if !order.valid() {
        return Err(Reply::error(
            409,
            "Choose a unique group name. Ungrouped is reserved.",
        ));
    }
    Ok(())
}
