//! The same edits for /groups here and proposals on a paired computer.
//! Each caller resolves row identities under its own access rules. Apply
//! to a draft only, since a failed edit can leave a partial result.
use super::{CommandOrder, Group, Row};
use crate::plain;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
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

pub enum Invalid {
    Position(usize),
    Other(u16, String),
}

/// What a position past the end of its list means. This computer's own
/// programs hear the range. A proposal takes the end instead: a refusal
/// would tell the proposing computer how many rows or groups are here.
#[derive(Clone, Copy, PartialEq)]
pub enum Past {
    Refused,
    End,
}

impl Invalid {
    pub fn new(status: u16, reason: impl Into<String>) -> Self {
        Self::Other(status, reason.into())
    }
}

pub fn apply(
    order: &mut CommandOrder,
    action: Change,
    past: Past,
    find: impl FnOnce(&str, Option<&str>) -> Result<Row, Invalid>,
) -> Result<(), Invalid> {
    let index = |name: &str| {
        let mut all = order.groups.iter();
        let as_it_is = |g: &Group| g.name.trim().to_lowercase() == name.trim().to_lowercase();
        // The window keeps a name as it was typed. Another computer reads
        // it made plain, and names the group by that.
        all.clone()
            .position(as_it_is)
            .or_else(|| all.position(|g| plain::same(&plain::group(&g.name), &plain::group(name))))
            .ok_or_else(|| {
                Invalid::new(
                    404,
                    "No such group. Create it first or check the group name.",
                )
            })
    };
    let valid = |name: &str| {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 60 || plain::name(name) != name {
            return Err(Invalid::new(
                400,
                "Use 1 to 60 visible characters for a group name.",
            ));
        }
        Ok(name.to_string())
    };
    let position = |n: usize, len: usize| {
        let at = match past {
            Past::End => n.min(len),
            Past::Refused if n > len => 0,
            Past::Refused => n,
        };
        at.checked_sub(1).ok_or(Invalid::Position(len))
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
            let key = find(&command, computer.as_deref())?;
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
        return Err(Invalid::new(
            409,
            "Choose a unique group name. Ungrouped is reserved.",
        ));
    }
    Ok(())
}
