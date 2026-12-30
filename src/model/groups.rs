//! Only the window's order. Editing it doesn't change script timestamps,
//! grants, chain steps or what another computer sees on the next transfer.
mod edit;
mod path;
use super::outline::{self, Nested, known_by, known_by_way};
use super::{CommandId, InstanceId};
pub use edit::{Change, Invalid, Past, apply, renamed};
pub use path::{MAX_NAME, NAME, add, find, make, missing, parts};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashSet;
use std::ops::Not;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Row {
    Here(CommandId),
    There(InstanceId, CommandId),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    pub color: usize,
    pub rows: Vec<Row>,
    /// How many groups it is in (`outline`).
    #[serde(default, skip_serializing_if = "outermost")]
    pub depth: usize,
    /// Its rows and the groups in it don't show.
    #[serde(default, skip_serializing_if = "Not::not")]
    pub folded: bool,
}

pub(super) fn outermost(depth: &usize) -> bool {
    *depth == 0
}

impl Nested for Group {
    fn name(&self) -> &str {
        &self.name
    }
    fn set_name(&mut self, name: String) {
        self.name = name;
    }

    fn depth(&self) -> usize {
        self.depth
    }

    fn set_depth(&mut self, depth: usize) {
        self.depth = depth;
    }
}

/// `groups` stand as `outline` says.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CommandOrder {
    pub alphabetical: bool,
    #[serde(deserialize_with = "mended")]
    pub groups: Vec<Group>,
    pub loose: Vec<Row>,
    /// The rows in no group don't show.
    #[serde(default, skip_serializing_if = "Not::not")]
    pub loose_folded: bool,
}

/// What of a project's list folds.
#[derive(Clone, Debug, PartialEq)]
pub enum Fold {
    /// One group, by the whole way to it: a program can move it meanwhile.
    Group(String),
    Ungrouped,
    All,
}

impl CommandOrder {
    /// Append newcomers once. A remote command may be absent simply because
    /// the user picked a different computer. Keep its place.
    pub fn include(&mut self, rows: &[Row]) {
        outline::settle(&mut self.groups);
        let live: HashSet<_> = rows.iter().copied().collect();
        let mut seen = HashSet::new();
        for list in self
            .groups
            .iter_mut()
            .map(|g| &mut g.rows)
            .chain([&mut self.loose])
        {
            list.retain(|r| (live.contains(r) || matches!(r, Row::There(..))) && seen.insert(*r));
        }
        self.loose.extend(rows.iter().filter(|r| !seen.contains(r)));
    }

    pub fn move_to(&mut self, row: Row, to: usize) {
        for group in &mut self.groups {
            group.rows.retain(|r| *r != row);
        }
        self.loose.retain(|r| *r != row);
        self.list(to).push(row);
    }

    pub fn list(&mut self, index: usize) -> &mut Vec<Row> {
        match self.groups.get_mut(index) {
            Some(g) => &mut g.rows,
            None => &mut self.loose,
        }
    }

    pub fn next_color(&self) -> usize {
        (0..)
            .find(|i| self.groups.iter().all(|g| g.color != *i))
            .unwrap()
    }

    /// Whether every group has a name that is no longer than it may be and
    /// goes by a way of its own, as programs name them, and none has the
    /// name of the rows in no group. A name can hold the
    /// sign between two of them: `Build > Release` beside a Build that has
    /// a Release would go by the same way.
    pub fn valid(&self) -> bool {
        let mut ways = HashSet::new();
        self.groups.iter().enumerate().all(|(i, g)| {
            let name = known_by(&g.name);
            let long = name.chars().count() > MAX_NAME;
            let fits = !name.is_empty() && !long && name != UNGROUPED;
            fits && ways.insert(known_by_way(&outline::full_name(&self.groups, i)))
        })
    }

    /// Takes the group at `i` away. What it held goes to the one it was in.
    pub fn remove(&mut self, i: usize) {
        let to = outline::parent(&self.groups, i).unwrap_or(usize::MAX);
        let gone = outline::remove(&mut self.groups, i);
        self.list(to).extend(gone.rows);
    }

    /// Folds what `what` says, or opens it again.
    pub fn fold(&mut self, what: &Fold, folded: bool) {
        match what {
            Fold::Group(name) => {
                if let Ok(i) = find(&self.groups, name) {
                    self.groups[i].folded = folded;
                }
            }
            Fold::Ungrouped => self.loose_folded = folded,
            Fold::All => {
                self.loose_folded = folded;
                self.groups.iter_mut().for_each(|g| g.folded = folded);
            }
        }
    }

    /// The lists of rows that show, from the top down.
    pub fn unfolded(&self) -> Vec<&[Row]> {
        let mut all = Vec::new();
        let mut folded = None;
        for g in &self.groups {
            if folded.is_some_and(|depth| g.depth > depth) {
                continue;
            }
            folded = g.folded.then_some(g.depth);
            if !g.folded {
                all.push(&g.rows[..]);
            }
        }
        // With no group, nothing over them folds them.
        if self.groups.is_empty() || !self.loose_folded {
            all.push(&self.loose);
        }
        all
    }

    /// The same with every group open, to tell whether someone arranged it
    /// anew and not only folded a part.
    pub fn open(&self) -> CommandOrder {
        let mut open = self.clone();
        open.fold(&Fold::All, false);
        open
    }
}

/// What the rows in no group go by, which no group can.
const UNGROUPED: &str = "ungrouped";

/// The groups of a file that anything may have written.
fn mended<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<Group>, D::Error> {
    let mut groups = Vec::deserialize(from)?;
    outline::mend(&mut groups);
    Ok(groups)
}

#[cfg(test)]
#[path = "groups_tests.rs"]
mod tests;
