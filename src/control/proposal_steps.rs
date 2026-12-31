//! The projects that the steps of a proposed chain name, looked at before
//! it goes out. Which project and command each names is for the computer it
//! goes to to say, as only that one knows what it tells this one.

use super::commands::names;
use super::proposal_find::There;
use crate::chain::Chain;
use crate::model::ProjectId;
use crate::proposals::{Named, Proposed, ProposedItem};
use crate::protocol::ProjectSummary;

/// Takes the project off each step that names the chain's own, `p`, as
/// that is what a step without one is of, and refuses any other for a
/// version of the app that would read past it.
pub(super) fn own_or_known(
    what: &mut Proposed,
    p: &ProjectSummary,
    there: &There,
) -> Result<(), String> {
    let Some(steps) = steps_of(what) else {
        return Ok(());
    };
    let mut each = steps.numbered().into_iter();
    if !there.reasons && each.any(|(_, s)| s.command.built_in.is_some()) {
        return Err(format!(
            "The version of Project Transfer on {} takes no built-in step in a chain. Ask its \
             user to update it, or leave that out.",
            there.name
        ));
    }
    // Where more than one there has the name, that computer asks for an id.
    let own = |given: &str| {
        let mut named = there
            .projects
            .iter()
            .filter(|q| names(given, &q.name, q.id));
        named.next().is_some_and(|q| q.id == p.id) && named.next().is_none()
    };
    let mut elsewhere = false;
    steps.each_mut(|step| {
        step.project = step.project.take().filter(|given| !own(given));
        elsewhere |= step.project.is_some();
    });
    match elsewhere && !there.options {
        true => Err(format!(
            "The version of Project Transfer on {} takes no step of another project in a chain. \
             Ask its user to update it, or leave that out.",
            there.name
        )),
        false => Ok(()),
    }
}

fn steps_of(what: &mut Proposed) -> Option<&mut Chain<Named>> {
    match what {
        Proposed::NewChain { steps, .. } => Some(steps),
        Proposed::ChangeChain { steps, .. } => steps.as_mut(),
        _ => None,
    }
}

/// Whether a step of `item` names the project `id`, one of those `there`
/// on the computer it goes to.
pub fn names_project(item: &ProposedItem, there: &[ProjectSummary], id: ProjectId) -> bool {
    let (Proposed::NewChain { steps, .. }
    | Proposed::ChangeChain {
        steps: Some(steps), ..
    }) = &item.what
    else {
        return false;
    };
    let Some(q) = there.iter().find(|q| q.id == id) else {
        return false;
    };
    let given = |named: &Named| {
        named
            .project
            .as_deref()
            .is_some_and(|g| names(g, &q.name, q.id))
    };
    steps.numbered().iter().any(|(_, s)| given(&s.command))
}

#[cfg(test)]
#[path = "proposal_steps_tests.rs"]
mod tests;
