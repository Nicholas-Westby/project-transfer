//! The same edits for /groups here and proposals on a paired computer.
//! Each caller resolves row identities under its own access rules. Apply
//! to a draft only, since a failed edit can leave a partial result.
use super::path::{find, make, parts, too_deep, valid};
use super::{CommandOrder, Row};
use crate::model::outline::{self, INTO};
use serde::{Deserialize, Serialize};

/// Where an edit names a group, one inside another goes by the whole way
/// to it (`path`).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    /// With the groups it is in, where they aren't there yet.
    Create {
        group: String,
    },
    /// `name` is the group's own, or a whole way, which moves it there too.
    Rename {
        group: String,
        name: String,
    },
    /// What it held goes to the group it was in.
    Delete {
        group: String,
    },
    Move {
        command: String,
        computer: Option<String>,
        group: String,
        position: Option<usize>,
    },
    /// `position` is among the groups beside it.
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

/// Where `name`, a group's new one, puts it: Some(None) for the outermost
/// ones, Some(Some(i)) for the group at `i`, None where it stays. And its
/// own name there.
pub fn renamed<'a>(
    order: &CommandOrder,
    name: &'a str,
) -> Result<(Option<Option<usize>>, &'a str), Invalid> {
    let way: Vec<&str> = parts(name).collect();
    let own = way.last().copied().unwrap_or_default();
    let to = match &way[..way.len().saturating_sub(1)] {
        [] if name.trim().starts_with(INTO.trim()) => Some(None),
        [] => None,
        to => Some(Some(find(&order.groups, &format!("> {}", to.join(INTO)))?)),
    };
    Ok((to, own))
}

pub fn apply(
    order: &mut CommandOrder,
    action: Change,
    past: Past,
    row: impl FnOnce(&str, Option<&str>) -> Result<Row, Invalid>,
) -> Result<(), Invalid> {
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
            if !make(order, &group)?.1 {
                return Err(taken());
            }
        }
        Change::Rename { group, name } => {
            let i = find(&order.groups, &group)?;
            let (to, own) = renamed(order, &name)?;
            order.groups[i].name = valid(own)?;
            if let Some(to) = to.filter(|to| *to != outline::parent(&order.groups, i)) {
                outline::put(&mut order.groups, i, to).ok_or_else(too_deep)?;
            }
        }
        Change::Delete { group } => {
            let i = find(&order.groups, &group)?;
            order.remove(i);
        }
        Change::Reorder { group, position: n } => {
            let i = find(&order.groups, &group)?;
            let beside = outline::children(&order.groups, outline::parent(&order.groups, i));
            let to = position(n, beside.len())?;
            outline::reorder(&mut order.groups, i, to);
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
                find(&order.groups, &group)?
            };
            let key = row(&command, computer.as_deref())?;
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
        return Err(taken());
    }
    Ok(())
}

fn taken() -> Invalid {
    Invalid::new(
        409,
        "Choose a name that no group beside it has. Ungrouped is reserved.",
    )
}
