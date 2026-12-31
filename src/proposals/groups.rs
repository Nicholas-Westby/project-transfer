//! One reviewable arrangement per project. In a project the proposing
//! computer has too, a move finds any command of this computer's, whether
//! that computer may run it or not: `layout` says what it may list of them,
//! which is their names, ids and groups. Elsewhere a move finds only the
//! ones it may run, and a refusal says nothing of the others. It never
//! hears of rows that other computers run, nor how many there are.
//! Resolve names on receipt and bind every move to that command or to an
//! earlier item, never a later command that happens to have the same name.
use super::{Item, Received, Runs, State, What, alike, command_name};
use crate::model::groups::{self, Change, CommandOrder, Past, Row};
use crate::model::outline;
use crate::model::{InstanceId, InstanceSettings, Project};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    edits: Vec<Change>,
    targets: Vec<Runs>,
}

pub struct Review {
    pub hash: String,
    pub lines: Vec<String>,
    /// The names of the commands it moves that other items, still waiting,
    /// add or change: those have to be accepted first.
    pub first: Vec<String>,
    pub order: CommandOrder,
}

impl Review {
    /// Why it can't be accepted yet.
    pub fn waits(&self) -> Option<String> {
        super::words::waits("This moves", &self.first)
    }
}

/// Why a plan can't be made of the layout as it is.
pub(super) enum Unfit {
    /// In words for whoever reads them.
    Said(String),
    /// An edit the layout doesn't take, in words for the program that
    /// proposed it: what to send instead.
    Edit(String),
}

impl Unfit {
    pub(super) fn for_program(self) -> String {
        match self {
            Unfit::Said(why) | Unfit::Edit(why) => why,
        }
    }

    /// This computer's user chose no name and sent no edit: for them, an
    /// edit that fitted when it came and doesn't now is one to reject.
    fn for_user(self) -> String {
        match self {
            Unfit::Said(why) => why,
            Unfit::Edit(_) => CHANGED.into(),
        }
    }
}

impl<S: Into<String>> From<S> for Unfit {
    fn from(why: S) -> Self {
        Unfit::Said(why.into())
    }
}

const CHANGED: &str = "The groups on this computer changed since this was proposed, and these \
                       edits no longer fit them. Reject the group changes.";

mod resolve;

pub(super) use resolve::{plan, words};

pub fn review(
    r: &Received,
    at: usize,
    projects: &[Project],
    settings: &InstanceSettings,
) -> Result<Review, String> {
    let item = r.items.get(at).ok_or("No such proposal item.")?;
    let What::Groups(plan) = &item.what else {
        return Err("No group edits.".into());
    };
    let p = projects
        .iter()
        .find(|p| p.id == item.project)
        .ok_or("This project is gone. Reject the group changes.")?;
    plan.preview(p, r.from, &r.items[..at], settings.command_order.get(&p.id))
        .map_err(Unfit::for_user)
}

impl Plan {
    pub fn requested(&self) -> Vec<String> {
        self.edits
            .iter()
            .map(|e| match e {
                Change::Move {
                    command,
                    group,
                    position,
                    ..
                } => {
                    let at = position.map_or_else(String::new, |n| format!(" at position {n}"));
                    format!("Move “{command}” to “{group}”{at}")
                }
                _ => description(e),
            })
            .collect()
    }

    pub(super) fn moves(&self, id: crate::model::CommandId) -> bool {
        self.targets.contains(&Runs::Command(id))
    }

    fn preview(
        &self,
        p: &Project,
        from: InstanceId,
        earlier: &[Item],
        before: Option<&CommandOrder>,
    ) -> Result<Review, Unfit> {
        words(&self.edits)?;
        let mut order = before.cloned().unwrap_or_default();
        let mut rows = super::layout::own_rows(p);
        let mut pending = HashMap::new();
        let mut first = vec![];
        let mut moves = vec![];
        let mut asked = self.edits.iter().filter_map(|e| match e {
            Change::Move { command, .. } => Some(command),
            _ => None,
        });
        for target in &self.targets {
            let asked = asked.next();
            let id = match target {
                Runs::Command(id) => *id,
                Runs::Elsewhere(_) | Runs::BuiltIn(_) => {
                    return Err("A group holds its own project's commands.".into());
                }
                Runs::Item(at) => {
                    let item = earlier
                        .get(*at)
                        .filter(|i| i.project == p.id && !matches!(i.what, What::Delete { .. }))
                        .ok_or("A group cannot move a command proposed for deletion.")?;
                    match item.state {
                        State::Accepted { command } => command,
                        State::Waiting => {
                            let label = match &item.what {
                                What::Change(c) if c.label.is_some() => {
                                    c.label.clone().unwrap_or_default()
                                }
                                What::ChangeChain(c) if c.label.is_some() => {
                                    c.label.clone().unwrap_or_default()
                                }
                                _ => command_name(item, std::slice::from_ref(p)),
                            };
                            if !first.contains(&label) {
                                first.push(label.clone());
                            }
                            // Temporary row only for the preview. The host refuses
                            // to save while any dependency is still waiting.
                            let id = super::parts::changes(item).unwrap_or_else(|| {
                                *pending.entry(at).or_insert_with(|| {
                                    let id = uuid::Uuid::new_v4();
                                    rows.push(Row::Here(id));
                                    id
                                })
                            });
                            moves.push((Row::Here(id), label));
                            continue;
                        }
                        _ => return Err(
                            "An item needed for this move was declined. Reject the group changes."
                                .into(),
                        ),
                    }
                }
            };
            let mut kept = p.commands.iter().filter(|c| !c.deleted);
            let c = kept.find(|c| c.id == id).ok_or_else(|| {
                let which = asked.map_or("A command", |name| name);
                format!("“{which}” is gone from this project. Reject the group changes.")
            })?;
            moves.push((Row::Here(id), c.label.clone()));
        }
        order.include(&rows);
        let mut moves = moves.into_iter();
        let mut lines = vec![];
        for (index, edit) in self.edits.iter().enumerate() {
            let mut row = None;
            let mut line = match edit {
                Change::Create { group } => {
                    let (within, names) = groups::missing(&order.groups, group);
                    let first = names.first().ok_or_else(taken)?;
                    unique(&order, within, first, None)?;
                    description(edit)
                }
                Change::Rename { group, name } => {
                    // Where one of them isn't there, the edit says so.
                    let there = groups::find(&order.groups, group);
                    if let (Ok(i), Ok((to, own))) = (there, groups::renamed(&order, name)) {
                        let to = to.unwrap_or_else(|| outline::parent(&order.groups, i));
                        unique(&order, to, own, Some(i))?;
                    }
                    description(edit)
                }
                Change::Delete { group } => {
                    let i = groups::find(&order.groups, group).ok();
                    let up = i.and_then(|i| outline::parent(&order.groups, i));
                    let to = up.map(|up| outline::full_name(&order.groups, up));
                    let to = to.as_deref().unwrap_or("Ungrouped");
                    match i.map(|i| outline::end(&order.groups, i) - i) {
                        Some(2..) => format!(
                            "Remove group “{group}”, move its commands to “{to}” and the groups \
                             in it a level up"
                        ),
                        _ => format!("Remove group “{group}” and move its commands to “{to}”"),
                    }
                }
                Change::Move { group, .. } => {
                    let (key, label) = moves.next().ok_or("Missing command for a move.")?;
                    row = Some(key);
                    let mut all = order.groups.iter();
                    let source = all.position(|g| g.rows.contains(&key)).map_or_else(
                        || "Ungrouped".into(),
                        |i| outline::full_name(&order.groups, i),
                    );
                    format!("Move “{label}” from “{source}” to “{group}”")
                }
                Change::Reorder { group, position } => {
                    let i = groups::find(&order.groups, group).ok();
                    let up = i.and_then(|i| outline::parent(&order.groups, i));
                    let beside = outline::children(&order.groups, up).len();
                    let to = (*position).min(beside);
                    format!("Move group “{group}” to position {to}")
                }
                _ => description(edit),
            };
            // A position past the end is the end, and the line says where
            // that is: how many rows or groups are here stays here.
            groups::apply(&mut order, edit.clone(), Past::End, |_, _| {
                row.ok_or_else(|| groups::Invalid::new(400, "Missing move."))
            })
            .map_err(|e| {
                let reason = match e {
                    // Only a position of 0, which no list has.
                    groups::Invalid::Position(_) => "Choose a valid position starting at 1.".into(),
                    groups::Invalid::Other(_, why) => why,
                };
                Unfit::Edit(format!("Group edit {} failed. {reason}", index + 1))
            })?;
            if let (Change::Move { position, .. }, Some(key)) = (edit, row) {
                line.push(' ');
                line.push_str(&placed(&order, key, *position));
            }
            lines.push(line);
        }
        if order.alphabetical && !self.targets.is_empty() {
            lines.push("The list is sorted by name. Positions apply in manual order.".into());
        }
        // What this computer's user folds meanwhile changes nothing here.
        let before = before.map(CommandOrder::open);
        let mut stamp = blake3::Hasher::new();
        serde_json::to_writer(&mut stamp, &(p.id, &p.name, from, self, before, &lines))
            .map_err(|e| e.to_string())?;
        Ok(Review {
            hash: stamp.finalize().to_hex().to_string(),
            lines,
            first,
            order,
        })
    }
}

/// Where a moved row came to stand, which is the end for a position past it.
fn placed(order: &CommandOrder, key: Row, asked: Option<usize>) -> String {
    let mut lists = order.groups.iter().map(|g| &g.rows).chain([&order.loose]);
    let len = lists.find(|rows| rows.contains(&key)).map_or(0, Vec::len);
    match asked {
        Some(n) if n <= len => format!("at position {n}"),
        _ => "at the end".into(),
    }
}

/// Whether `name` reads like no other group's of the ones in `within`,
/// but for the one at `itself`.
fn unique(
    order: &CommandOrder,
    within: Option<usize>,
    name: &str,
    itself: Option<usize>,
) -> Result<(), Unfit> {
    let mut beside = outline::children(&order.groups, within).into_iter();
    if alike(name, "Ungrouped")
        || beside.any(|i| itself != Some(i) && alike(&order.groups[i].name, name))
    {
        return Err(taken());
    }
    Ok(())
}

fn taken() -> Unfit {
    Unfit::Edit("Choose a distinct group name. Ungrouped is reserved.".into())
}

fn description(edit: &Change) -> String {
    match edit {
        Change::Create { group } => {
            format!("Create group “{group}”")
        }
        Change::Rename { group, name } => {
            format!("Rename group “{group}” to “{name}”")
        }
        Change::Delete { group } => {
            format!("Remove group “{group}” and keep its commands")
        }
        Change::Reorder { group, position } => {
            format!("Move group “{group}” to position {position}")
        }
        Change::Sort { alphabetical: true } => "Sort commands by name in every group".into(),
        Change::Sort {
            alphabetical: false,
        } => "Use manual order in every group".into(),

        Change::Move { .. } => unreachable!("move names depend on the host"),
    }
}

#[cfg(test)]
#[path = "groups_tests.rs"]
mod tests;
