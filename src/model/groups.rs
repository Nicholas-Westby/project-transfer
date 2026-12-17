//! Only the window's order. Editing it doesn't change script timestamps,
//! grants, chain steps or what another computer sees on the next transfer.
mod edit;
use super::{CommandId, InstanceId};
pub use edit::{Change, Invalid, Past, apply};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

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
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CommandOrder {
    pub alphabetical: bool,
    pub groups: Vec<Group>,
    pub loose: Vec<Row>,
}

impl CommandOrder {
    /// Append newcomers once. A remote command may be absent simply because
    /// the user picked a different computer. Keep its place.
    pub fn include(&mut self, rows: &[Row]) {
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

    pub fn accepts(&self, name: &str) -> bool {
        let name = name.trim().to_lowercase();
        !name.is_empty()
            && name != "ungrouped"
            && !self
                .groups
                .iter()
                .any(|g| g.name.trim().to_lowercase() == name)
    }

    pub fn valid(&self) -> bool {
        let mut names = HashSet::from([String::new(), "ungrouped".to_string()]);
        self.groups
            .iter()
            .all(|g| names.insert(g.name.trim().to_lowercase()))
    }
}

#[test]
fn a_remote_copy_cannot_displace_the_local_one() {
    let id = CommandId::new_v4();
    let here = Row::Here(id);
    let there = Row::There(InstanceId::new_v4(), id);
    let mut order = CommandOrder::default();
    order.include(&[here, there]);
    order.groups.push(Group::default());
    order.move_to(there, 0);
    order.include(&[here]);
    order.include(&[here, there]);
    assert_eq!(order.groups[0].rows, [there]);
    assert_eq!(order.loose, [here]);
    order.include(&[]);
    assert!(order.loose.is_empty());
}
