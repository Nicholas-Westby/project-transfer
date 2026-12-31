//! A second project beside `check::tests::site`, whose commands the chains
//! of tests run too.

use super::super::check::tests::{DESK, LAPTOP, SITE, site};
use super::super::{Here, Item, ItemProblem, Named, Proposed, ProposedItem, Runs, take_in};
use crate::chain::testing::{chain, step};
use crate::chain::{Chain, CommandRef, When, allow};
use crate::model::{Command, InstanceId, Project, ProjectId};
use uuid::Uuid;

pub const TOOLS: Uuid = Uuid::from_u128(3);
pub const FORMAT: Uuid = Uuid::from_u128(30);
pub const PUBLISH: Uuid = Uuid::from_u128(31);
pub const NIGHTLY: Uuid = Uuid::from_u128(32);
pub const RELEASE: Uuid = Uuid::from_u128(33);

/// `tools`: `Format`, which the laptop may run, `Publish`, which only the
/// desk may, and `Nightly`, a chain of the two for the desk.
pub fn tools() -> Project {
    let mut p = site();
    (p.id, p.name) = (TOOLS, "tools".into());
    p.folders[0].id = Uuid::from_u128(4);
    p.folders[0].local_path = Some("/dev/tools".into());
    p.primary = p.folders[0].id;
    (p.commands[0].id, p.commands[0].label) = (FORMAT, "Format".into());
    (p.commands[1].id, p.commands[1].label) = (PUBLISH, "Publish".into());
    let steps = chain([step(FORMAT).on(When::Always), step(PUBLISH)]);
    let nightly = running(&[], &p, (NIGHTLY, "Nightly"), steps, &[DESK]);
    p.commands.push(nightly);
    p
}

/// `Site` with `Release`, which runs `Deploy` and then `Publish` of
/// `tools`, for `who`.
pub fn releasing(who: &[InstanceId]) -> Project {
    let mut p = site();
    let deploy = p.commands[1].id;
    let steps = chain([
        step(CommandRef::from(deploy)).on(When::Always),
        step(CommandRef::new(TOOLS, PUBLISH, SITE)),
    ]);
    let release = running(&[tools()], &p, (RELEASE, "Release"), steps, who);
    p.commands.push(release);
    p
}

/// The chain `steps` of `p`, which `who` may run.
fn running(
    others: &[Project],
    p: &Project,
    (id, label): (Uuid, &str),
    steps: Chain,
    who: &[InstanceId],
) -> Command {
    let mut c = p.commands[1].clone();
    (c.id, c.label, c.line) = (id, label.into(), String::new());
    let texts = steps.texts(others, p);
    c.chain = Some(steps);
    allow(&mut c, who.to_vec(), texts);
    c
}

/// The step `name` of `project`, as a program names it.
pub fn of(project: &str, name: &str) -> Named {
    Named {
        project: Some(project.into()),
        ..Named::from(name)
    }
}

/// The command `id` of `tools`, as a step of `Site` runs it.
pub fn there(id: Uuid) -> Runs {
    Runs::Elsewhere(CommandRef::new(TOOLS, id, SITE))
}

pub fn item(project: ProjectId, what: Proposed) -> ProposedItem {
    ProposedItem {
        options: Default::default(),
        project,
        note: String::new(),
        reason: "One run in place of two.".into(),
        what,
    }
}

pub type Taken = Result<Vec<Item>, Vec<ItemProblem>>;

/// Laptop, which has the projects in `both` too, proposes `items`.
pub fn asked(items: &[ProposedItem], projects: &[Project], both: &[ProjectId]) -> Taken {
    let here = Here {
        orders: &Default::default(),
        projects,
        custom: &[],
        from: LAPTOP,
        who: "Laptop",
        me: "Desktop",
        both,
    };
    take_in(items, &here)
}
