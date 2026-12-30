//! What a paired computer may learn of how this one arranges its commands,
//! so that a program there can propose where each goes: the ids, names and
//! groups of the rows, in projects that both computers have, while this
//! computer's user takes proposals (`net::handlers::groups`). It tells
//! these of commands that computer may not run too, and nothing else of
//! any: no script nor a hash of one, no inputs, no description, not who may
//! run it or how many may. A row that another computer runs is left out,
//! as that is for the other computer to tell. With them go the ignore rules
//! of those projects, which every transfer this computer starts carries too.

use super::ignores::Told;
use crate::ignore_rules::IgnoreSpec;
use crate::model::groups::Row;
use crate::model::{CommandId, InstanceSettings, Project, ProjectId, outline};
use serde::{Deserialize, Serialize};

/// What a computer asked for its groups says.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum Layouts {
    /// One for each project both have.
    Of(Vec<Layout>),
    /// Its user takes no proposals, so it tells nothing.
    Off { reason: String },
}

/// A project's rows, in the order its user gave them.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Layout {
    pub project: ProjectId,
    pub groups: Vec<ToldGroup>,
    pub ungrouped: Vec<ToldRow>,
    /// None from a version that takes no edits of them.
    #[serde(default)]
    pub ignores: Option<Told>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ToldGroup {
    /// With the groups it is in, as an edit names it (`groups::path`).
    pub name: String,
    pub commands: Vec<ToldRow>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ToldRow {
    pub id: CommandId,
    pub name: String,
}

/// What a computer may learn that has the projects in `both` too, as it
/// showed (`proposals::both_have`).
pub fn layouts(projects: &[Project], s: &InstanceSettings, both: &[ProjectId]) -> Vec<Layout> {
    let both = projects.iter().filter(|p| both.contains(&p.id));
    both.map(|p| layout(p, s)).collect()
}

/// The rows of `p` that this computer keeps itself.
pub(super) fn own_rows(p: &Project) -> Vec<Row> {
    let kept = p.commands.iter().filter(|c| !c.deleted);
    kept.map(|c| Row::Here(c.id)).collect()
}

fn layout(p: &Project, s: &InstanceSettings) -> Layout {
    let mut order = s.command_order.get(&p.id).cloned().unwrap_or_default();
    // One added since the order was saved goes last, as in the window.
    order.include(&own_rows(p));
    let told = |rows: &[Row]| {
        let own = rows.iter().filter_map(|r| match r {
            Row::Here(id) => p.commands.iter().find(|c| c.id == *id),
            Row::There(..) => None,
        });
        own.map(|c| ToldRow {
            id: c.id,
            name: c.label.clone(),
        })
        .collect()
    };
    Layout {
        project: p.id,
        groups: order
            .groups
            .iter()
            .enumerate()
            .map(|(i, g)| ToldGroup {
                name: outline::full_name(&order.groups, i),
                commands: told(&g.rows),
            })
            .collect(),
        ungrouped: told(&order.loose),
        ignores: Some(Told {
            own: s.project_ignores.get(&p.id).cloned().unwrap_or_default(),
            everywhere: IgnoreSpec::from_settings(s),
        }),
    }
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
